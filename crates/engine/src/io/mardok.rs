use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::sync::{Mutex, OnceLock};
use std::thread::JoinHandle;

use serde::Deserialize;
use serde_json::{Value, json};

use super::{State, input_format, valid_journal_name};
use crate::{CmdError, Session};

const MAX_OUTPUT: usize = 4 * 1024 * 1024;
const MAX_DISPLAY_BYTES: u64 = 256 * 1024;
const MAX_REPORT_BYTES: u64 = 64 * 1024;

pub(super) struct LogFile(PathBuf);

impl LogFile {
    pub(super) fn write_temp(text: &str) -> Result<Self, String> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!("wordcraft-mardok-log-{}-{}.log", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = options.open(&path).map_err(|e| format!("Failed to create temporary log file: {e}"))?;
        let log_file = Self(path);
        file.write_all(text.as_bytes()).map_err(|e| format!("Failed to write temporary log file: {e}"))?;
        file.flush().map_err(|e| format!("Failed to flush temporary log file: {e}"))?;
        Ok(log_file)
    }

    pub(super) fn path(&self) -> &Path {
        &self.0
    }

    pub(super) fn read_tail(&self, max_bytes: u64) -> String {
        let Ok(mut file) = File::open(&self.0) else {
            return String::new();
        };
        let len = file.metadata().map(|m| m.len()).unwrap_or(0);
        let mut prefix = String::new();
        if len > max_bytes {
            let offset = len - max_bytes;
            if file.seek(SeekFrom::Start(offset)).is_ok() {
                prefix = format!("… showing last {} KiB of {} …\n", max_bytes / 1024, self.0.display());
            }
        }
        let mut bytes = Vec::with_capacity(len.min(max_bytes) as usize);
        if file.read_to_end(&mut bytes).is_err() {
            return String::new();
        }
        let text = String::from_utf8_lossy(&bytes);
        if prefix.is_empty() {
            text.into_owned()
        } else {
            let body = text.split_once('\n').map_or(text.as_ref(), |(_, rest)| rest);
            format!("{prefix}{body}")
        }
    }
}

impl Drop for LogFile {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.0);
    }
}

struct JobResult {
    log_file: Option<LogFile>,
    report: Value,
    success: bool,
    truncated: bool,
}

pub(super) struct Job {
    receiver: Receiver<JobResult>,
    _handle: JoinHandle<()>,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Task {
    Parse { input: PathBuf, input_format: String, journal: String, formats: Vec<String> },
    Convert { input: PathBuf, input_format: String, journal: String, output_format: String },
    Semantic { article_json: PathBuf, journal: String },
    References { article_json: PathBuf, journal: String },
    Structure { paths: Vec<PathBuf> },
}

fn failed(error: impl std::fmt::Display) -> CmdError {
    CmdError::Failed(format!("Mardok: {error}"))
}

#[derive(Clone, Deserialize)]
pub(super) struct Paths {
    pub(super) journals_dir: PathBuf,
    pub(super) work_root: PathBuf,
}

pub(super) fn paths() -> Result<Paths, String> {
    if crate::file_access::current().is_some() {
        return Err("Mardok does not support automation filesystem confinement".into());
    }
    static PATHS: OnceLock<Paths> = OnceLock::new();
    if let Some(paths) = PATHS.get() {
        return Ok(paths.clone());
    }
    let result = invoke(|command| {
        command.arg("info");
    });
    if !result.success {
        return Err(result.report["error"].as_str().unwrap_or("Mardok path discovery failed").into());
    }
    let paths: Paths = serde_json::from_value(result.report).map_err(|e| format!("Invalid Mardok paths: {e}"))?;
    let _ = PATHS.set(paths.clone());
    Ok(paths)
}

pub(super) fn work_directory(journal: &str, stem: &str) -> Option<PathBuf> {
    Some(paths().ok()?.work_root.join(journal).join(stem))
}

pub(super) fn list_journals_in(dir: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut names: Vec<String> = entries
        .flatten()
        .filter_map(|entry| {
            if !entry.path().is_dir() {
                return None;
            }
            let name = entry.file_name().into_string().ok()?;
            if name.is_empty() || name.starts_with('.') || !valid_journal_name(&name) {
                return None;
            }
            Some(name)
        })
        .collect();
    names.sort();
    names
}

pub(super) fn journals() -> Vec<String> {
    if crate::file_access::current().is_some() {
        return Vec::new();
    }
    paths().map_or_else(|_| Vec::new(), |paths| list_journals_in(&paths.journals_dir))
}

pub(super) fn read_display_logs(log_file: Option<&LogFile>) -> String {
    log_file.map_or_else(String::new, |file| plain(&file.read_tail(MAX_DISPLAY_BYTES)))
}

pub(super) fn prepare_task(s: &Session, action: &str, explicit_input: Option<&Path>) -> Result<Task, CmdError> {
    let input = explicit_input
        .or_else(|| if action == "parse" { s.path.as_deref() } else { s.mardok.article_input(s.path.as_deref()) })
        .ok_or_else(|| failed("Choose an input file"))?;
    let settings = &s.mardok.settings;
    match action {
        "parse" | "import" => {
            let input_format = input_format(input).ok_or_else(|| failed("DOCX, ODT, JSON, IDML, DesignCraft or AsciiDoc input required"))?.to_owned();
            let formats: Vec<String> = settings.formats.iter().filter(|f| super::FORMATS.contains(&f.as_str())).cloned().collect();
            if formats.is_empty() {
                return Err(failed("Select at least one output format"));
            }
            if formats.iter().any(|f| f == "asciidoc") && input_format != "docx" {
                return Err(failed("AsciiDoc export requires DOCX input; deselect AsciiDoc for other article inputs"));
            }
            let input = std::fs::canonicalize(input).map_err(failed)?;
            Ok(Task::Parse { input, input_format, journal: settings.journal.clone(), formats })
        }
        "toAsciiDoc" | "toDocx" => {
            let expected = if action == "toAsciiDoc" { "docx" } else { "asciidoc" };
            if input_format(input) != Some(expected) {
                return Err(failed(if action == "toAsciiDoc" { "Choose a DOCX file" } else { "Choose an AsciiDoc (.adoc or .asciidoc) file" }));
            }
            let input = std::fs::canonicalize(input).map_err(failed)?;
            Ok(Task::Convert {
                input,
                input_format: expected.into(),
                journal: settings.journal.clone(),
                output_format: if action == "toAsciiDoc" { "asciidoc" } else { "docx" }.into(),
            })
        }
        "semantic" => {
            let path = s.mardok.article_json(input).ok_or_else(|| failed("Matching article JSON not found"))?;
            let article_json = std::fs::canonicalize(path).map_err(failed)?;
            Ok(Task::Semantic { article_json, journal: settings.journal.clone() })
        }
        "references" => {
            let path = s.mardok.article_json(input).ok_or_else(|| failed("Matching article JSON not found"))?;
            let article_json = std::fs::canonicalize(path).map_err(failed)?;
            Ok(Task::References { article_json, journal: settings.journal.clone() })
        }
        "structure" | "xml" => {
            let raw_paths = if action == "xml" || input.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml")) {
                vec![input.to_path_buf()]
            } else {
                s.mardok.xml_files(input)
            };
            if raw_paths.is_empty() {
                return Err(failed("No input files found"));
            }
            let paths = raw_paths.into_iter().map(|p| std::fs::canonicalize(p).map_err(failed)).collect::<Result<Vec<_>, _>>()?;
            Ok(Task::Structure { paths })
        }
        _ => Err(failed("Unknown action")),
    }
}

pub(super) fn start(s: &mut Session, action: &str, explicit_input: Option<&Path>) -> Result<(), CmdError> {
    let task = prepare_task(s, action, explicit_input)?;
    let (sender, receiver) = sync_channel(1);
    let handle = std::thread::Builder::new()
        .name("wordcraft-mardok".into())
        .spawn(move || {
            let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(move || execute(task)));
            let result = match outcome {
                Ok(result) => result,
                Err(payload) => {
                    let message = panic_message(payload);
                    finish_job(
                        format!("Mardok panicked: {message}\n"),
                        json!({"complete": false, "error": format!("Mardok panicked: {message}")}),
                        false,
                        false,
                    )
                }
            };
            let _ = sender.send(result);
        })
        .map_err(failed)?;
    s.mardok.log_file = None;
    s.mardok.job = Some(Job { receiver, _handle: handle });
    s.mardok.action = Some(action.into());
    s.mardok.input = explicit_input.map(Path::to_path_buf).or_else(|| s.path.clone());
    if action == "import" {
        s.mardok.imported_input = explicit_input.map(Path::to_path_buf);
    } else if action == "parse" {
        s.mardok.imported_input = None;
    } else if !matches!(action, "xml" | "toAsciiDoc" | "toDocx") {
        s.mardok.input = s.mardok.article_input(s.path.as_deref()).map(Path::to_path_buf);
    }
    s.mardok.outcome = None;
    s.mardok.report = Value::Null;
    s.mardok.open = true;
    Ok(())
}

fn finish_job(logs: String, mut report: Value, success: bool, truncated: bool) -> JobResult {
    match LogFile::write_temp(&logs) {
        Ok(file) => JobResult { log_file: Some(file), report, success, truncated },
        Err(error) => {
            if report.is_object() && report.get("error").is_none() {
                report["error"] = json!(error);
            }
            JobResult { log_file: None, report, success: false, truncated }
        }
    }
}

fn panic_message(payload: Box<dyn std::any::Any + Send>) -> String {
    if let Some(text) = payload.downcast_ref::<&str>() {
        (*text).to_owned()
    } else if let Some(text) = payload.downcast_ref::<String>() {
        text.clone()
    } else {
        "unexpected internal error".to_owned()
    }
}

fn execute(task: Task) -> JobResult {
    if let Task::Convert { .. } = &task {
        return convert(&task);
    }
    if let Task::Parse { input, input_format, journal, formats } = &task
        && formats.iter().any(|f| f == "asciidoc")
    {
        let conversion =
            Task::Convert { input: input.clone(), input_format: input_format.clone(), journal: journal.clone(), output_format: "asciidoc".into() };
        let remaining: Vec<_> = formats.iter().filter(|f| *f != "asciidoc").cloned().collect();
        if remaining.is_empty() {
            return convert(&conversion);
        }
        let mut parsed =
            execute(Task::Parse { input: input.clone(), input_format: input_format.clone(), journal: journal.clone(), formats: remaining });
        if !parsed.success {
            return parsed;
        }
        let converted = convert(&conversion);
        let logs = converted.log_file.as_ref().map_or_else(String::new, |file| file.read_tail(MAX_OUTPUT as u64));
        if let Some(file) = &parsed.log_file {
            let appended = OpenOptions::new().append(true).open(file.path()).and_then(|mut out| {
                let remaining = (MAX_OUTPUT + 1) as u64 - out.metadata()?.len().min((MAX_OUTPUT + 1) as u64);
                out.write_all(&logs.as_bytes()[..logs.len().min(remaining as usize)])
            });
            if let Err(error) = appended {
                return finish_job(logs, json!({"complete": false, "error": error.to_string()}), false, false);
            }
        }
        parsed.truncated |= converted.truncated
            || parsed.log_file.as_ref().is_some_and(|file| std::fs::metadata(file.path()).is_ok_and(|m| m.len() > MAX_OUTPUT as u64));
        if !converted.success {
            parsed.success = false;
            parsed.report = converted.report;
        } else {
            parsed.report["output"] = converted.report["output"].clone();
            for key in ["errors", "warnings"] {
                parsed.report[key] = json!(parsed.report[key].as_u64().unwrap_or(0) + converted.report[key].as_u64().unwrap_or(0));
            }
        }
        return parsed;
    }
    let parsing = matches!(task, Task::Parse { .. });
    let mut result = invoke(|command| task.configure(command));
    if parsing && result.success {
        let logs = result.log_file.as_ref().map_or_else(String::new, |file| file.read_tail(MAX_OUTPUT as u64));
        let counts = progress_counts(&logs);
        result.report["errors"] = counts["errors"].clone();
        result.report["warnings"] = counts["warnings"].clone();
    }
    result
}

impl Task {
    pub(super) fn configure(&self, command: &mut Command) {
        match self {
            Self::Parse { input, input_format, journal, formats } => {
                command
                    .args(["parse", "--journal", journal, "--input-format", input_format, "--output-formats", &formats.join(","), "--"])
                    .arg(input);
            }
            Self::Convert { input, input_format, journal, output_format } => {
                command
                    .args(["parse", "article", "--journal", journal, "--input-format", input_format, "--output-formats", output_format, "--"])
                    .arg(input);
            }
            Self::Semantic { article_json, journal } => {
                command.args(["semantic", "--journal", journal, "--"]).arg(article_json);
            }
            Self::References { article_json, journal } => {
                command.args(["references", "--journal", journal, "--"]).arg(article_json);
            }
            Self::Structure { paths } => {
                command.args(["structure", "--"]).args(paths);
            }
        }
    }
}

fn convert(task: &Task) -> JobResult {
    let result = (|| -> Result<JobResult, String> {
        let Task::Convert { input, journal, output_format, .. } = task else { return Err("Expected a conversion task".into()) };
        let stem = input.file_stem().ok_or("Input has no filename")?;
        let mut filename = stem.to_os_string();
        filename.push(if output_format == "asciidoc" { ".adoc" } else { ".docx" });
        let output = paths()?.work_root.join(journal).join(stem).join(filename);
        let logs = LogFile::write_temp("")?;
        let mut command = Command::new("mardok");
        task.configure(&mut command);
        let execution = run_process(&mut command, &logs).and_then(|status| {
            if !status.success() {
                return Err(format!("Mardok conversion exited with {status}"));
            }
            if !output.is_file() {
                return Err(format!("Mardok did not create the converted file: {}", output.display()));
            }
            let mut report = progress_counts(&logs.read_tail(MAX_OUTPUT as u64));
            report["complete"] = json!(true);
            report["output"] = json!(output);
            Ok(report)
        });
        let (report, success) = match execution {
            Ok(report) => (report, true),
            Err(error) => {
                let mut file = OpenOptions::new().append(true).open(logs.path()).map_err(|e| e.to_string())?;
                writeln!(file, "\n[ERROR]\t{error}").map_err(|e| e.to_string())?;
                (json!({"complete": false, "error": error}), false)
            }
        };
        let truncated = std::fs::metadata(logs.path()).map_err(|e| e.to_string())?.len() > MAX_OUTPUT as u64;
        Ok(JobResult { log_file: Some(logs), report, success, truncated })
    })();
    result.unwrap_or_else(|error| finish_job(format!("[ERROR]\t{error}\n"), json!({"complete": false, "error": error}), false, false))
}

fn invoke(configure: impl FnOnce(&mut Command)) -> JobResult {
    let result = (|| -> Result<JobResult, String> {
        let logs = LogFile::write_temp("")?;
        let report_file = LogFile::write_temp("")?;
        let mut command = Command::new("mardok");
        command.args(["automation", "--protocol", "1", "--report"]).arg(report_file.path());
        configure(&mut command);
        let execution = run_process(&mut command, &logs).and_then(|status| {
            let report = read_report(report_file.path()).map_err(|error| format!("Mardok exited with {status}. {error}"))?;
            if !status.success() || report["success"] != true {
                return Err(report["error"].as_str().map_or_else(|| format!("Mardok exited with {status}"), str::to_owned));
            }
            Ok(report)
        });
        let (report, success) = match execution {
            Ok(report) => (report, true),
            Err(error) => {
                let mut file = OpenOptions::new().append(true).open(logs.path()).map_err(|e| e.to_string())?;
                writeln!(file, "\n[ERROR]\t{error}").map_err(|e| e.to_string())?;
                (json!({"complete": false, "error": error}), false)
            }
        };
        let truncated = std::fs::metadata(logs.path()).map_err(|e| e.to_string())?.len() > MAX_OUTPUT as u64;
        Ok(JobResult { log_file: Some(logs), report, success, truncated })
    })();
    result.unwrap_or_else(|error| finish_job(format!("[ERROR]\t{error}\n"), json!({"complete": false, "error": error}), false, false))
}

fn run_process(command: &mut Command, logs: &LogFile) -> Result<ExitStatus, String> {
    let output = OpenOptions::new().append(true).open(logs.path()).map_err(|e| e.to_string())?;
    let sink = Mutex::new((output, 0usize));
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| format!("Could not run mardok from PATH: {error}. Install Mardok with scripts/install in its repository."))?;
    let stdout = child.stdout.take().ok_or_else(|| "Mardok stdout is unavailable".to_owned())?;
    let stderr = child.stderr.take().ok_or_else(|| "Mardok stderr is unavailable".to_owned())?;
    std::thread::scope(|scope| {
        let stdout = scope.spawn(|| drain_output(stdout, &sink));
        let stderr = scope.spawn(|| drain_output(stderr, &sink));
        let status = child.wait().map_err(|e| e.to_string());
        let stdout = stdout.join().map_err(|_| "Mardok stdout reader terminated".to_owned())?;
        let stderr = stderr.join().map_err(|_| "Mardok stderr reader terminated".to_owned())?;
        stdout?;
        stderr?;
        status
    })
}

fn drain_output(mut source: impl Read, sink: &Mutex<(File, usize)>) -> Result<(), String> {
    let mut buffer = [0u8; 8192];
    loop {
        let read = match source.read(&mut buffer) {
            Ok(0) => return Ok(()),
            Ok(read) => read,
            Err(error) if error.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(error.to_string()),
        };
        let mut output = sink.lock().map_err(|e| e.to_string())?;
        let keep = read.min((MAX_OUTPUT + 1).saturating_sub(output.1));
        output.0.write_all(&buffer[..keep]).map_err(|e| e.to_string())?;
        output.1 += keep;
    }
}

pub(super) fn read_report(path: &Path) -> Result<Value, String> {
    let file = File::open(path).map_err(|e| e.to_string())?;
    if file.metadata().map_err(|e| e.to_string())?.len() > MAX_REPORT_BYTES {
        return Err("Mardok returned an oversized automation report".into());
    }
    let report: Value = serde_json::from_reader(file.take(MAX_REPORT_BYTES))
        .map_err(|error| format!("Mardok returned an invalid automation report: {error}. Update Mardok with scripts/install in its repository."))?;
    if report["protocol"] != 1
        || !report["success"].is_boolean()
        || !report["complete"].is_boolean()
        || (report["complete"] == true && (!report["errors"].is_u64() || !report["warnings"].is_u64()))
    {
        return Err("Mardok returned an incompatible automation report. Update Mardok with scripts/install in its repository.".into());
    }
    Ok(report)
}

fn plain(text: &str) -> String {
    static ANSI: std::sync::OnceLock<Option<regex::Regex>> = std::sync::OnceLock::new();
    ANSI.get_or_init(|| regex::Regex::new("\u{1b}\\[[0-9;]*m").ok())
        .as_ref()
        .map_or_else(|| text.to_owned(), |re| re.replace_all(text, "").into_owned())
}

fn progress_counts(stdout: &str) -> Value {
    let mut errors = 0u64;
    let mut warnings = 0u64;
    for line in plain(stdout).lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("[ERROR]") {
            errors += 1;
        } else if trimmed.starts_with("[WARNING]") {
            warnings += 1;
        }
    }
    json!({"errors": errors, "warnings": warnings})
}

pub(super) fn poll(state: &mut State) -> bool {
    let Some(job) = state.job.as_mut() else { return false };
    match job.receiver.try_recv() {
        Ok(result) => {
            state.log_file = result.log_file;
            state.report = result.report;
            state.report["process_success"] = json!(result.success);
            state.report["truncated"] = json!(result.truncated);
            state.outcome = Some(
                if !result.success {
                    "failed"
                } else if result.truncated || state.report["complete"] == false {
                    "incomplete report"
                } else if state.report["errors"].as_u64().unwrap_or(0) > 0 || state.report["warnings"].as_u64().unwrap_or(0) > 0 {
                    "completed with findings"
                } else {
                    "completed"
                }
                .into(),
            );
            state.job = None;
            true
        }
        Err(TryRecvError::Empty) => false,
        Err(TryRecvError::Disconnected) => {
            state.outcome = Some("failed".into());
            state.report = json!({"complete": false, "process_success": false, "error": "Mardok worker terminated unexpectedly"});
            state.job = None;
            true
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn subprocess_output_is_drained_and_bounded_for_both_streams() {
        const CHILD: &str = "WORDCRAFT_MARDOK_OUTPUT_TEST";
        if std::env::var_os(CHILD).is_some() {
            let output = vec![b'x'; MAX_OUTPUT + 8192];
            std::io::stdout().write_all(&output).unwrap();
            std::io::stderr().write_all(&output).unwrap();
            return;
        }
        let logs = LogFile::write_temp("").unwrap();
        let mut command = Command::new(std::env::current_exe().unwrap());
        command.args(["--exact", "mardok::process::tests::subprocess_output_is_drained_and_bounded_for_both_streams", "--nocapture"]).env(CHILD, "1");
        assert!(run_process(&mut command, &logs).unwrap().success());
        let bytes = std::fs::metadata(logs.path()).unwrap().len();
        assert!(bytes > 0 && bytes <= (MAX_OUTPUT + 1) as u64);
        assert!(read_report(logs.path()).is_err());
    }

    #[test]
    fn missing_executable_reports_installation_instructions() {
        let logs = LogFile::write_temp("").unwrap();
        let mut command = Command::new(logs.path().join("missing-mardok"));
        assert!(run_process(&mut command, &logs).unwrap_err().contains("Install Mardok"));
    }
}
