use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::json;

use super::{State, process};
use crate::Session;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!("wordcraft-mardok-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        let created = std::fs::create_dir(&path);
        assert!(created.is_ok(), "{created:?}");
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let removed = std::fs::remove_dir_all(&self.0);
        assert!(removed.is_ok(), "{removed:?}");
    }
}

#[test]
fn matching_output_preserves_dots_and_unicode_in_document_names() {
    let scratch = Scratch::new();
    let input = scratch.0.join("artículo.v2.docx");
    let output = scratch.0.join("artículo.v2");
    std::fs::create_dir(&output).unwrap();
    let json = output.join("artículo.v2.json");
    std::fs::write(&json, "{}").unwrap();
    let mut state = State::default();
    state.settings.output_directory = Some(output.clone());
    assert_eq!(state.article_json(&input), Some(json));
    std::fs::write(output.join("artículo.v2.xml"), "").unwrap();
    std::fs::write(output.join("artículo.v2-en.XML"), "").unwrap();
    std::fs::write(output.join("unrelated.xml"), "").unwrap();
    std::fs::create_dir(output.join("directory.xml")).unwrap();
    let xml = state.xml_files(&input);
    assert!(xml.iter().all(|path| path.is_file()));
    assert!(!xml.iter().any(|path| path.ends_with("unrelated.xml")));
    assert!(xml.iter().any(|path| path.ends_with("artículo.v2-en.XML")));
    assert!(state.article_json(&scratch.0.join("other.docx")).is_none());
}

#[test]
fn validation_gates_track_files_and_save_state() {
    let scratch = Scratch::new();
    let mut session = Session::new(wordcraft_doc::Document::new());
    session.path = Some(scratch.0.join("1234.ODT"));
    session.run("mardok.settings", &json!({"journal": "test", "output_directory": scratch.0.join("1234")})).unwrap();
    assert!(session.why_disabled("mardok.parse").is_none());
    assert!(session.why_disabled("mardok.semantic").is_some());
    let output = scratch.0.join("1234");
    std::fs::create_dir(&output).unwrap();
    std::fs::write(output.join("1234.json"), "{}").unwrap();
    assert!(session.why_disabled("mardok.semantic").is_none());
    assert!(session.why_disabled("mardok.references").is_none());
    assert!(session.why_disabled("mardok.structure").is_some());
    std::fs::write(output.join("1234.xml"), "").unwrap();
    assert!(session.why_disabled("mardok.structure").is_none());
    session.dirty = true;
    assert!(session.run("mardok.parse", &json!({})).is_err());
    assert!(session.why_disabled("mardok.semantic").is_none());
}

#[test]
fn invalid_settings_leave_existing_settings_unchanged() {
    let mut session = Session::new(wordcraft_doc::Document::new());
    session.run("mardok.settings", &json!({"journal": "test", "formats": ["json", "pdf"]})).unwrap();
    let before = session.run("mardok.settings", &json!({})).unwrap();
    assert!(session.run("mardok.settings", &json!({"journal": "changed", "formats": ["jats-xml"]})).is_err());
    assert_eq!(session.run("mardok.settings", &json!({})).unwrap(), before);
    assert!(session.run("mardok.settings", &json!({"journal": "../other"})).is_err());
}

#[test]
fn production_environment_uses_production_config_and_output_directories() {
    let mut state = State::default();
    let input = PathBuf::from("/tmp/1234.docx");
    assert!(state.output_directory(&input).is_none());
    state.settings.journal = "reus".into();
    match process::paths() {
        Ok(paths) => {
            let expected = paths.work_root.join("reus/1234");
            assert_eq!(state.output_directory(&input), Some(expected.clone()));
            assert!(!expected.starts_with("resources/journals"), "output directory should use production path: {}", expected.display());
            assert!(paths.journals_dir.ends_with("mardok/journals"), "unexpected journals dir: {}", paths.journals_dir.display());
        }
        Err(error) => {
            assert!(state.output_directory(&input).is_none());
            assert!(error.contains("Install Mardok") || error.contains("Update Mardok"), "{error}");
        }
    }
}

#[test]
fn journal_discovery_lists_sorted_valid_subdirectories_only() {
    let scratch = Scratch::new();
    std::fs::create_dir(scratch.0.join("reus")).unwrap();
    std::fs::create_dir(scratch.0.join("alpha-1")).unwrap();
    std::fs::create_dir(scratch.0.join(".hidden")).unwrap();
    std::fs::create_dir(scratch.0.join("invalid name")).unwrap();
    std::fs::write(scratch.0.join("plain-file"), "").unwrap();
    assert_eq!(process::list_journals_in(&scratch.0), vec!["alpha-1".to_owned(), "reus".to_owned()]);
}

#[test]
fn temp_log_file_is_read_on_demand_and_removed_when_replaced_or_dropped() {
    let scratch = Scratch::new();
    let xml = scratch.0.join("article.xml");
    std::fs::write(&xml, "<article/>").unwrap();
    let mut session = Session::new(wordcraft_doc::Document::new());
    session.mardok.write_logs("first run output\n").unwrap();
    let first_path = session.mardok.log_path().unwrap().to_path_buf();
    assert!(first_path.is_file());
    assert_eq!(session.mardok.read_logs(), "first run output\n");
    let result = session.run("mardok.xml", &json!({"path": xml.to_string_lossy(), "wait": true})).unwrap();
    assert!(!first_path.exists(), "previous temp log file should be deleted when a new action starts");
    let second_path = PathBuf::from(result["log_file"].as_str().unwrap());
    assert!(second_path.is_file());
    drop(session);
    assert!(!second_path.exists(), "temp log file should be deleted when session drops");
}

#[test]
fn reports_keep_semantic_errors_without_duplicating_raw_output() {
    let log = process::LogFile::write_temp(r#"{"protocol":1,"success":true,"complete":true,"errors":2,"warnings":1}"#).unwrap();
    let report = process::read_report(log.path()).unwrap();
    assert!(report["errors"].as_u64().unwrap() > 0);
    assert!(report["warnings"].as_u64().unwrap() > 0);
    assert!(report.get("raw").is_none());
    assert!(report.get("findings").is_none());
}

#[test]
fn missing_or_malformed_validation_reports_are_incomplete() {
    for invalid in [
        "",
        "unexpected output",
        r#"{"findings":[42]}"#,
        r#"{"protocol":2,"success":true,"complete":true,"errors":0,"warnings":0}"#,
        r#"{"protocol":1,"success":true,"complete":true,"errors":-1,"warnings":0}"#,
        r#"{"protocol":1,"success":true,"complete":true}"#,
    ] {
        let file = process::LogFile::write_temp(invalid).unwrap();
        assert!(process::read_report(file.path()).is_err(), "{invalid}");
    }
    let file = process::LogFile::write_temp(r#"{"protocol":1,"success":false,"complete":false,"error":"Invalid XML"}"#).unwrap();
    let failure = process::read_report(file.path()).unwrap();
    assert_eq!(failure["success"], false);
    assert_eq!(failure["complete"], false);
    assert_eq!(failure["error"], "Invalid XML");
}

#[test]
fn structure_reports_aggregate_counts_across_translations() {
    let file = process::LogFile::write_temp(r#"{"protocol":1,"success":true,"complete":true,"errors":1,"warnings":1}"#).unwrap();
    let report = process::read_report(file.path()).unwrap();
    assert!(report["errors"].as_u64().unwrap() > 0 && report["warnings"].as_u64().unwrap() > 0);
    let paths = vec![PathBuf::from("1234.xml"), PathBuf::from("1234-en.xml")];
    let task = process::Task::Structure { paths: paths.clone() };
    let mut command = std::process::Command::new("mardok");
    task.configure(&mut command);
    assert_eq!(command.get_args().skip(2).collect::<Vec<_>>(), paths.iter().map(|path| path.as_os_str()).collect::<Vec<_>>());
}

#[test]
fn confined_automation_cannot_launch_mardok_or_read_its_results() {
    let scratch = Scratch::new();
    let roots = crate::file_access::AutomationRoots::new(Some(&scratch.0), Some(&scratch.0)).unwrap().unwrap();
    let mut session = Session::new(wordcraft_doc::Document::new());
    crate::file_access::confine(Some(&roots), || {
        assert!(session.run("mardok.parse", &json!({})).is_err());
        assert!(session.run("mardok.import", &json!({"path": "article.json"})).is_err());
        assert!(session.run("mardok.xml", &json!({"path": "article.xml"})).is_err());
        assert!(session.run("mardok.toAsciiDoc", &json!({"path": "article.docx"})).is_err());
        assert!(session.run("mardok.toDocx", &json!({"path": "article.adoc"})).is_err());
        assert!(session.run("mardok.status", &json!({})).is_err());
        assert!(session.run("mardok.settings", &json!({"journal": "other"})).is_err());
        assert!(process::journals().is_empty());
    });
}

#[test]
fn reference_validation_targets_article_json_directly_in_memory() {
    let scratch = Scratch::new();
    let input = scratch.0.join("1234.docx");
    let directory = scratch.0.join("1234");
    std::fs::write(&input, "").unwrap();
    std::fs::create_dir(&directory).unwrap();
    let json_path = directory.join("1234.json");
    std::fs::write(&json_path, json!({"metadata": {}, "references": []}).to_string()).unwrap();
    let mut session = Session::new(wordcraft_doc::Document::new());
    session.path = Some(input);
    session.run("mardok.settings", &json!({"journal": "test", "output_directory": directory})).unwrap();
    let task = process::prepare_task(&session, "references", None).unwrap();
    assert_eq!(task, process::Task::References { article_json: std::fs::canonicalize(&json_path).unwrap(), journal: "test".into() });
}

#[test]
fn parsing_prepares_explicit_library_formats_including_scielo_markup() {
    let scratch = Scratch::new();
    let input = scratch.0.join("--article with spaces.docx");
    std::fs::write(&input, "").unwrap();
    let mut session = Session::new(wordcraft_doc::Document::new());
    session.path = Some(input.clone());
    session.run("mardok.settings", &json!({"journal": "test"})).unwrap();
    let task = process::prepare_task(&session, "parse", None).unwrap();
    let process::Task::Parse { input: prepared, input_format, journal, formats } = task else {
        panic!("expected parse task");
    };
    assert_eq!(prepared, std::fs::canonicalize(&input).unwrap());
    assert_eq!(input_format, "docx");
    assert_eq!(journal, "test");
    assert!(formats.iter().any(|format| format == "scielo-markup"));
    assert!(formats.iter().any(|format| format == "scielo-xml"));
    assert!(!formats.iter().any(|format| format == "all"));
}

#[test]
fn importing_prepares_every_supported_input_without_an_open_document() {
    let scratch = Scratch::new();
    let mut session = Session::new(wordcraft_doc::Document::new());
    session.dirty = true;
    session.run("mardok.settings", &json!({"journal": "test", "formats": ["json"]})).unwrap();
    assert!(session.why_disabled("mardok.import").is_none());
    for (extension, expected) in [
        ("DOCX", "docx"),
        ("ODT", "odt"),
        ("JSON", "json"),
        ("IDML", "idml"),
        ("DesignCraft", "designcraft"),
        ("ADOC", "asciidoc"),
        ("AsciiDoc", "asciidoc"),
    ] {
        let input = scratch.0.join(format!("article.{extension}"));
        std::fs::write(&input, "").unwrap();
        let task = process::prepare_task(&session, "import", Some(&input)).unwrap();
        let process::Task::Parse { input: prepared, input_format, .. } = task else {
            panic!("expected parse task");
        };
        assert_eq!(prepared, std::fs::canonicalize(input).unwrap());
        assert_eq!(input_format, expected);
    }
    assert!(session.run("mardok.import", &json!({"path": "article.html"})).is_err());
    assert!(session.run("mardok.import", &json!({"path": "article.xml"})).is_err());
    assert!(session.mardok.input.is_none());
    session.run("mardok.settings", &json!({"formats": []})).unwrap();
    assert!(session.why_disabled("mardok.import").is_some());
}

#[test]
fn deselecting_designcraft_and_pdf_exports_only_selected_formats() {
    let scratch = Scratch::new();
    let input = scratch.0.join("10125.json");
    std::fs::write(&input, "{}").unwrap();
    let mut session = Session::new(wordcraft_doc::Document::new());
    session.run("mardok.settings", &json!({"journal": "reus", "formats": ["json", "html", "scielo-xml", "scielo-markup", "idml", "epub"]})).unwrap();
    let task = process::prepare_task(&session, "import", Some(&input)).unwrap();
    let mut command = std::process::Command::new("mardok");
    task.configure(&mut command);
    let args: Vec<_> = command.get_args().collect();
    let selection = args.windows(2).find(|pair| pair[0] == "--output-formats").unwrap()[1];
    assert_eq!(selection, "json,html,scielo-xml,scielo-markup,idml,epub");
    session.run("mardok.settings", &json!({"formats": ["designcraft", "pdf"]})).unwrap();
    let task = process::prepare_task(&session, "import", Some(&input)).unwrap();
    let mut command = std::process::Command::new("mardok");
    task.configure(&mut command);
    let args: Vec<_> = command.get_args().collect();
    let selection = args.windows(2).find(|pair| pair[0] == "--output-formats").unwrap()[1];
    assert_eq!(selection, "designcraft,pdf");
}

#[test]
fn asciidoc_export_accepts_docx_and_rejects_other_article_inputs_before_starting() {
    let scratch = Scratch::new();
    let mut session = Session::new(wordcraft_doc::Document::new());
    session.run("mardok.settings", &json!({"journal": "test", "formats": ["json", "asciidoc"]})).unwrap();
    let input = scratch.0.join("article.docx");
    std::fs::write(&input, "").unwrap();
    let task = process::prepare_task(&session, "import", Some(&input)).unwrap();
    let process::Task::Parse { formats, .. } = task else { panic!("expected parse task") };
    assert!(formats.iter().any(|f| f == "asciidoc"));
    assert!(formats.iter().any(|f| f == "json"));
    for extension in ["odt", "json", "idml", "designcraft", "adoc"] {
        let input = scratch.0.join(format!("article.{extension}"));
        assert!(session.run("mardok.import", &json!({"path": input})).unwrap_err().to_string().contains("AsciiDoc export requires DOCX"));
        assert!(!session.mardok.busy());
        assert!(session.mardok.imported_input.is_none());
    }
}

#[test]
fn conversions_select_their_own_direction_without_changing_article_context_or_unsaved_work() {
    let scratch = Scratch::new();
    let mut session = Session::new(wordcraft_doc::Document::new());
    assert!(session.why_disabled("mardok.toAsciiDoc").is_some());
    session.run("mardok.settings", &json!({"journal": "test", "formats": []})).unwrap();
    session.run("text.insert", &json!({"text": "Unsaved document"})).unwrap();
    session.mardok.imported_input = Some(scratch.0.join("imported.json"));
    let before = session.doc.clone();
    for (action, extension, expected_input, expected_output) in
        [("toAsciiDoc", "DOCX", "docx", "asciidoc"), ("toDocx", "ADOC", "asciidoc", "docx"), ("toDocx", "AsciiDoc", "asciidoc", "docx")]
    {
        assert!(session.why_disabled(&format!("mardok.{action}")).is_none());
        let input = scratch.0.join(format!("--artículo.v2 with spaces.{extension}"));
        std::fs::write(&input, "").unwrap();
        let task = process::prepare_task(&session, action, Some(&input)).unwrap();
        let process::Task::Convert { input: prepared, input_format, output_format, .. } = task else { panic!("expected conversion task") };
        assert_eq!(prepared, std::fs::canonicalize(input).unwrap());
        assert_eq!(input_format, expected_input);
        assert_eq!(output_format, expected_output);
    }
    for (command, input) in [("mardok.toAsciiDoc", "article.adoc"), ("mardok.toDocx", "article.docx")] {
        assert!(session.run(command, &json!({"path": input})).is_err());
    }
    assert!(session.doc.same_content(&before));
    assert!(session.dirty);
    assert_eq!(session.mardok.imported_input, Some(scratch.0.join("imported.json")));
    assert!(!session.mardok.busy());
}

#[test]
fn imported_article_keeps_the_edited_document_and_targets_its_own_validation_outputs() {
    let scratch = Scratch::new();
    let input = scratch.0.join("imported.docx");
    let output = scratch.0.join("imported");
    std::fs::write(&input, "").unwrap();
    std::fs::create_dir(&output).unwrap();
    let article_json = output.join("imported.json");
    let xml = output.join("imported.xml");
    std::fs::write(&article_json, "{}").unwrap();
    std::fs::write(&xml, "<article/>").unwrap();
    let mut session = Session::new(wordcraft_doc::Document::new());
    session.path = Some(scratch.0.join("edited.docx"));
    session.run("text.insert", &json!({"text": "Unsaved article"})).unwrap();
    let before = session.doc.clone();
    let original_path = session.path.clone();
    session.run("mardok.settings", &json!({"journal": "test", "formats": ["json"], "output_directory": output})).unwrap();
    let result = session.run("mardok.import", &json!({"path": input, "wait": true})).unwrap();
    assert_eq!(result["outcome"], "failed");
    assert!(session.doc.same_content(&before));
    assert_eq!(session.path, original_path);
    assert!(session.dirty);
    assert_eq!(result["input"], json!(input));
    assert_eq!(result["article_json"], json!(article_json));
    for action in ["semantic", "references", "structure"] {
        assert!(session.why_disabled(&format!("mardok.{action}")).is_none());
    }
    assert_eq!(
        process::prepare_task(&session, "references", None).unwrap(),
        process::Task::References { article_json: std::fs::canonicalize(article_json).unwrap(), journal: "test".into() }
    );
    assert_eq!(
        process::prepare_task(&session, "structure", None).unwrap(),
        process::Task::Structure { paths: vec![std::fs::canonicalize(&xml).unwrap()] }
    );
    session.run("mardok.xml", &json!({"path": xml, "wait": true})).unwrap();
    assert_eq!(session.mardok.imported_input, Some(input));
    assert!(session.why_disabled("mardok.references").is_none());
    std::fs::write(session.path.as_ref().unwrap(), "").unwrap();
    session.dirty = false;
    session.run("mardok.parse", &json!({"wait": true})).unwrap();
    assert!(session.mardok.imported_input.is_none());
    assert_eq!(session.mardok.input, original_path);
}

#[test]
fn standalone_xml_validation_runs_without_journal_or_article_json() {
    let scratch = Scratch::new();
    let xml = scratch.0.join("article.XML");
    std::fs::write(&xml, "<article/>").unwrap();
    let mut session = Session::new(wordcraft_doc::Document::new());
    session.path = Some(scratch.0.join("unrelated.docx"));
    session.dirty = true;
    assert!(session.why_disabled("mardok.xml").is_none());
    let task = process::prepare_task(&session, "xml", Some(&xml)).unwrap();
    assert_eq!(task, process::Task::Structure { paths: vec![std::fs::canonicalize(&xml).unwrap()] });
    assert!(session.run("mardok.xml", &json!({"path": "not-xml.docx"})).is_err());
    let result = session.run("mardok.xml", &json!({"path": xml.to_string_lossy(), "wait": true})).unwrap();
    assert_eq!(result["busy"], false);
    assert!(result["log_file"].as_str().is_some_and(|p| PathBuf::from(p).is_file()));
    if process::paths().is_ok_and(|paths| paths.journals_dir.parent().unwrap().join("jats-1.1-schema.toml").is_file()) {
        assert_eq!(result["report"]["complete"], true);
    } else {
        assert_eq!(result["outcome"], "failed");
        assert!(result["report"]["error"].as_str().is_some_and(|e| !e.is_empty()));
    }
    session.path = Some(xml);
    session.dirty = false;
    assert!(session.why_disabled("mardok.structure").is_none());
}
