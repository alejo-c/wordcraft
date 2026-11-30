use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, TryRecvError, sync_channel};
use std::thread::JoinHandle;

use mardok_core::format::{InputFormat, OutputFormat};
use mardok_parser::designcraft::export::{ExportFormat, export_packages};
use mardok_validator::sps::validate::{Report as SpsReport, ValidateOptions};
use mardok_validator::{MessageType, ReferenceValidator, Validator};
use rayon::prelude::{IntoParallelRefIterator, ParallelIterator};
use serde_json::{Value, json};

use super::{State, input_format, valid_journal_name};
use crate::{CmdError, Session};

const MAX_OUTPUT: usize = 4 * 1024 * 1024;
const MAX_DISPLAY_BYTES: u64 = 256 * 1024;
const ALL_MESSAGES: [MessageType; 4] = [MessageType::Info, MessageType::Warning, MessageType::Error, MessageType::Ok];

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
    Parse { input: PathBuf, input_format: InputFormat, journal: String, formats: Vec<OutputFormat> },
    Semantic { article_json: PathBuf, journal: String },
    References { article_json: PathBuf, journal: String },
    Structure { paths: Vec<PathBuf> },
}

fn failed(error: impl std::fmt::Display) -> CmdError {
    CmdError::Failed(format!("Mardok: {error}"))
}

pub(super) fn work_directory(journal: &str, stem: &str) -> PathBuf {
    mardok_core::config::get_work_dir(journal, stem)
}

pub(super) fn journals_dir() -> PathBuf {
    mardok_core::config::get_journals_config_dir()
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
    list_journals_in(&journals_dir())
}

pub(super) fn read_display_logs(log_file: Option<&LogFile>) -> String {
    log_file.map_or_else(String::new, |file| file.read_tail(MAX_DISPLAY_BYTES))
}

fn parse_input_format(path: &Path) -> Option<InputFormat> {
    match input_format(path)? {
        "docx" => Some(InputFormat::DOCX),
        "odt" => Some(InputFormat::ODT),
        "json" => Some(InputFormat::JSON),
        "idml" => Some(InputFormat::IDML),
        "designcraft" => Some(InputFormat::DesignCraft),
        _ => None,
    }
}

fn parse_output_format(name: &str) -> Option<OutputFormat> {
    match name {
        "json" => Some(OutputFormat::JSON),
        "html" => Some(OutputFormat::HTML),
        "scielo-xml" => Some(OutputFormat::SciELOXML),
        "scielo-markup" => Some(OutputFormat::SciELOMarkup),
        "designcraft" => Some(OutputFormat::DesignCraft),
        "pdf" => Some(OutputFormat::PDF),
        "idml" => Some(OutputFormat::IDML),
        "epub" => Some(OutputFormat::EPUB),
        _ => None,
    }
}

pub(super) fn prepare_task(s: &Session, action: &str, explicit_input: Option<&Path>) -> Result<Task, CmdError> {
    let input = explicit_input
        .or_else(|| if action == "parse" { s.path.as_deref() } else { s.mardok.article_input(s.path.as_deref()) })
        .ok_or_else(|| failed("Choose an input file"))?;
    let settings = &s.mardok.settings;
    match action {
        "parse" | "import" => {
            let input_format = parse_input_format(input).ok_or_else(|| failed("DOCX, ODT, JSON, IDML or DesignCraft input required"))?;
            let formats: Vec<OutputFormat> = settings.formats.iter().filter_map(|f| parse_output_format(f)).collect();
            if formats.is_empty() {
                return Err(failed("Select at least one output format"));
            }
            let input = std::fs::canonicalize(input).map_err(failed)?;
            Ok(Task::Parse { input, input_format, journal: settings.journal.clone(), formats })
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
    // Drop and remove the previous temporary log file before tracking the new action.
    s.mardok.log_file = None;
    s.mardok.job = Some(Job { receiver, _handle: handle });
    s.mardok.action = Some(action.into());
    s.mardok.input = explicit_input.map(Path::to_path_buf).or_else(|| s.path.clone());
    if action == "import" {
        s.mardok.imported_input = explicit_input.map(Path::to_path_buf);
    } else if action == "parse" {
        s.mardok.imported_input = None;
    } else if action != "xml" {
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

fn truncate_output(text: String) -> (String, bool) {
    if text.len() <= MAX_OUTPUT {
        return (text, false);
    }
    let mut end = MAX_OUTPUT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (text[..end].to_owned(), true)
}

fn execute(task: Task) -> JobResult {
    match task {
        Task::Parse { input, input_format, journal, formats } => run_parse(&input, input_format, &journal, &formats),
        Task::Semantic { article_json, journal } => run_semantic(&article_json, &journal),
        Task::References { article_json, journal } => run_references(&article_json, &journal),
        Task::Structure { paths } => run_structure(&paths),
    }
}

fn run_parse(input: &Path, input_format: InputFormat, journal: &str, formats: &[OutputFormat]) -> JobResult {
    let (result, progress) = mardok_core::progress::capture(|| -> Result<(), String> {
        let article = mardok_parser::parse_from(input, journal, input_format).map_err(|e| format!("{e:#}"))?;
        let work_dir = mardok_core::config::get_work_dir(&article.metadata.journal.acronim, &article.metadata.id);
        std::fs::create_dir_all(&work_dir).map_err(|e| format!("Failed to create output directory {}: {e}", work_dir.display()))?;
        write_outputs(&article, formats)
    });
    let mut raw = progress.join("\n");
    if !raw.is_empty() {
        raw.push('\n');
    }
    match result {
        Ok(()) => {
            let (logs, truncated) = truncate_output(plain(&raw));
            let report = report("parse", &logs);
            finish_job(logs, report, true, truncated)
        }
        Err(error) => {
            raw.push_str(&format!("[ERROR]\t{error}\n"));
            let (logs, truncated) = truncate_output(plain(&raw));
            let mut report = report("parse", &logs);
            report["error"] = json!(error);
            finish_job(logs, report, false, truncated)
        }
    }
}

fn write_outputs(article: &mardok_core::article::Article, formats: &[OutputFormat]) -> Result<(), String> {
    let mut direct = Vec::new();
    let mut exports = Vec::new();
    let mut wants_designcraft = false;
    for &format in formats {
        match format {
            OutputFormat::DesignCraft => wants_designcraft = true,
            OutputFormat::PDF => {
                wants_designcraft = true;
                exports.push(ExportFormat::Pdf);
            }
            OutputFormat::IDML => {
                wants_designcraft = true;
                exports.push(ExportFormat::Idml);
            }
            OutputFormat::EPUB => {
                wants_designcraft = true;
                exports.push(ExportFormat::Epub);
            }
            other => direct.push(other),
        }
    }
    let run_direct = || -> Result<(), String> {
        for format in direct {
            mardok_parser::parse_to(article, format).map_err(|e| format!("{e:#}"))?;
        }
        Ok(())
    };
    let run_layout = || -> Result<(), String> {
        if !wants_designcraft {
            return Ok(());
        }
        let packages = mardok_parser::designcraft::save_designcraft(article).map_err(|e| format!("{e:#}"))?;
        if !exports.is_empty() {
            exports.par_iter().try_for_each(|format| export_packages(&packages, *format)).map_err(|e| format!("{e:#}"))?;
        }
        Ok(())
    };
    let (direct_res, layout_res) = rayon::join(run_direct, run_layout);
    direct_res?;
    layout_res?;
    Ok(())
}

fn run_semantic(article_json: &Path, journal: &str) -> JobResult {
    let (result, progress) = mardok_core::progress::capture(|| -> Result<String, String> {
        let mut buffer = Validator::new().validate_config().render(&ALL_MESSAGES);
        let article = mardok_parser::parse_from(article_json, journal, InputFormat::JSON).map_err(|e| format!("{e:#}"))?;
        buffer.push_str(&Validator::new().validate(&article).render(&ALL_MESSAGES));
        Ok(buffer)
    });
    match result {
        Ok(rendered) => {
            let (logs, truncated) = truncate_output(plain(&rendered));
            let report = report("semantic", &logs);
            finish_job(logs, report, true, truncated)
        }
        Err(error) => {
            let mut combined = progress.join("\n");
            if !combined.is_empty() {
                combined.push('\n');
            }
            combined.push_str(&format!("[ERROR]\t{error}\n"));
            let (logs, truncated) = truncate_output(plain(&combined));
            let report = json!({"complete": false, "error": error});
            finish_job(logs, report, false, truncated)
        }
    }
}

fn run_references(article_json: &Path, journal: &str) -> JobResult {
    let result = (|| -> Result<String, String> {
        let journal_path = journals_dir().join(journal).join("config.toml");
        let journal_meta = mardok_parser::journal::load_journal_metadata(&journal_path).map_err(|e| format!("{e:#}"))?;
        let bytes = std::fs::read(article_json).map_err(|e| format!("Failed to read {}: {e}", article_json.display()))?;
        let article: Value = serde_json::from_slice(&bytes).map_err(|e| format!("Invalid article JSON: {e}"))?;
        let references_value = article.get("references").filter(|r| r.is_array()).ok_or_else(|| "Article JSON has no references array".to_owned())?;
        let references: Vec<mardok_core::reference::Reference> =
            serde_json::from_value(references_value.clone()).map_err(|e| format!("Invalid references JSON: {e}"))?;
        let validator = ReferenceValidator::new().validate(&references, journal_meta.formatting.max_authors_display);
        Ok(validator.render(&ALL_MESSAGES))
    })();
    match result {
        Ok(rendered) => {
            let (logs, truncated) = truncate_output(plain(&rendered));
            let report = report("references", &logs);
            finish_job(logs, report, true, truncated)
        }
        Err(error) => {
            let (logs, truncated) = truncate_output(format!("[ERROR]\t{error}\n"));
            let report = json!({"complete": false, "error": error});
            finish_job(logs, report, false, truncated)
        }
    }
}

fn sps_counts(sps: &SpsReport) -> (u64, u64) {
    (sps.errors() as u64, sps.warnings() as u64)
}

fn run_structure(paths: &[PathBuf]) -> JobResult {
    let results: Vec<(u64, u64, String)> = paths
        .par_iter()
        .map(|xml| match mardok_validator::sps::validate::validate(ValidateOptions { xml_path: xml, legacy_dtd: false, packtools_findings: None }) {
            Ok(r) => {
                let (errors, warnings) = sps_counts(&r);
                let text = mardok_validator::sps::validate::format_text(&r, xml);
                (errors, warnings, text)
            }
            Err(error) => {
                let message = format!("{error:#}");
                (1, 0, format!("=== SPS validation: {} ===\nerror: {message}\n", xml.display()))
            }
        })
        .collect();
    let errors: u64 = results.iter().map(|(e, _, _)| *e).sum();
    let warnings: u64 = results.iter().map(|(_, w, _)| *w).sum();
    let raw_logs: String = results.iter().map(|(_, _, text)| text.as_str()).collect();
    let (logs, truncated) = truncate_output(plain(&raw_logs));
    let report = json!({"complete": !results.is_empty(), "errors": errors, "warnings": warnings});
    finish_job(logs, report, true, truncated)
}

fn plain(text: &str) -> String {
    static ANSI: std::sync::OnceLock<Option<regex::Regex>> = std::sync::OnceLock::new();
    ANSI.get_or_init(|| regex::Regex::new("\u{1b}\\[[0-9;]*m").ok())
        .as_ref()
        .map_or_else(|| text.to_owned(), |re| re.replace_all(text, "").into_owned())
}

pub(super) fn report(action: &str, stdout: &str) -> Value {
    if matches!(action, "structure" | "xml") {
        let decoded: Result<Vec<Value>, _> = serde_json::Deserializer::from_str(stdout).into_iter::<Value>().collect();
        let Ok(reports) = decoded else {
            return json!({"complete": false, "error": "Mardok returned an invalid structure report"});
        };
        let complete = !reports.is_empty()
            && reports.iter().all(|r| r["findings"].as_array().is_some_and(|f| f.iter().all(Value::is_object)) || r["error"].is_string());
        if !complete {
            return json!({"complete": false, "error": "Mardok returned an invalid structure report"});
        }
        let errors: u64 = reports
            .iter()
            .map(|report| {
                let finding_errors = report
                    .get("findings")
                    .and_then(Value::as_array)
                    .map_or(0, |f| f.iter().filter(|finding| finding["severity"] == "error").count() as u64);
                finding_errors + u64::from(report["error"].is_string())
            })
            .sum();
        let warnings: u64 = reports.iter().filter_map(|report| report["warnings"].as_u64()).sum();
        return json!({"complete": true, "errors": errors, "warnings": warnings});
    }
    let mut errors = 0u64;
    let mut warnings = 0u64;
    let mut tagged = 0usize;
    for line in plain(stdout).lines() {
        let trimmed = line.trim_start();
        if trimmed.starts_with("[ERROR]") {
            errors += 1;
            tagged += 1;
        } else if trimmed.starts_with("[WARNING]") {
            warnings += 1;
            tagged += 1;
        } else if trimmed.starts_with("[INFO]") || trimmed.starts_with("[OK]") {
            tagged += 1;
        }
    }
    json!({"complete": action == "parse" || tagged > 0, "errors": errors, "warnings": warnings})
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
