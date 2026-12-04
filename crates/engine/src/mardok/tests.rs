use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use mardok_core::format::{InputFormat, OutputFormat};
use mardok_parser::designcraft::export::ExportFormat;
use serde_json::json;

use super::{State, process};
use crate::Session;

struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let path = std::env::temp_dir().join(format!("wordcraft-mardok-test-{}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
        std::fs::create_dir(&path).unwrap();
        Self(path)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        std::fs::remove_dir_all(&self.0).unwrap();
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
    assert!(matches!(mardok_core::config::detect_environment(), mardok_core::config::Environment::Production));
    let journals_dir = process::journals_dir();
    assert!(journals_dir.ends_with("mardok/journals"), "unexpected journals dir: {}", journals_dir.display());
    let mut state = State::default();
    let input = PathBuf::from("/tmp/1234.docx");
    assert!(state.output_directory(&input).is_none());
    state.settings.journal = "reus".into();
    let expected = mardok_core::config::get_work_dir("reus", "1234");
    assert_eq!(state.output_directory(&input), Some(expected.clone()));
    assert!(!expected.starts_with("resources/journals"), "output directory should use production path: {}", expected.display());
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
    let report = process::report("semantic", "\u{1b}[31m[ERROR]\u{1b}[0m\tMissing article title\n[WARNING]\tMissing DOI\n[OK]\tReferences checked\n");
    assert!(report["errors"].as_u64().unwrap() > 0);
    assert!(report["warnings"].as_u64().unwrap() > 0);
    assert!(report.get("raw").is_none());
    assert!(report.get("findings").is_none());
}

#[test]
fn missing_or_malformed_validation_reports_are_incomplete() {
    assert_eq!(process::report("structure", "unexpected output")["complete"], false);
    assert_eq!(process::report("structure", "")["complete"], false);
    assert_eq!(process::report("structure", r#"{"findings":[42]}"#)["complete"], false);
    assert_eq!(process::report("semantic", "")["complete"], false);
    assert_eq!(process::report("references", "")["complete"], false);
    let failure = process::report("structure", r#"{"file":"1234.xml","error":"Invalid XML"}"#);
    assert!(failure["errors"].as_u64().unwrap() > 0);
}

#[test]
fn structure_reports_aggregate_counts_across_translations() {
    let first = json!({"file": "1234.xml", "errors": 1, "warnings": 0, "findings": [
        {"severity": "error", "code": "SPS-ID", "line": 5, "column": 2, "message": "Missing ID"}
    ]});
    let second = json!({"file": "1234-en.xml", "errors": 0, "warnings": 1, "findings": [
        {"severity": "warning", "code": "SPS-REF", "line": 9, "column": 1, "message": "Missing reference"}
    ]});
    let report = process::report("structure", &format!("{first}\n{second}\n"));
    assert!(report["errors"].as_u64().unwrap() > 0 && report["warnings"].as_u64().unwrap() > 0);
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
    assert_eq!(input_format, InputFormat::DOCX);
    assert_eq!(journal, "test");
    assert!(formats.contains(&OutputFormat::SciELOMarkup));
    assert!(formats.contains(&OutputFormat::SciELOXML));
    assert!(!formats.contains(&OutputFormat::All));
}

#[test]
fn importing_prepares_every_supported_input_without_an_open_document() {
    let scratch = Scratch::new();
    let mut session = Session::new(wordcraft_doc::Document::new());
    session.dirty = true;
    session.run("mardok.settings", &json!({"journal": "test", "formats": ["json"]})).unwrap();
    assert!(session.why_disabled("mardok.import").is_none());
    for (extension, expected) in [
        ("DOCX", InputFormat::DOCX),
        ("ODT", InputFormat::ODT),
        ("JSON", InputFormat::JSON),
        ("IDML", InputFormat::IDML),
        ("DesignCraft", InputFormat::DesignCraft),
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
    let process::Task::Parse { formats, .. } = process::prepare_task(&session, "import", Some(&input)).unwrap() else {
        panic!("expected parse task");
    };
    let plan = process::output_plan(&formats);
    assert!(!plan.keep_designcraft);
    assert_eq!(plan.direct, vec![OutputFormat::JSON, OutputFormat::HTML, OutputFormat::SciELOXML, OutputFormat::SciELOMarkup]);
    assert_eq!(plan.exports, vec![ExportFormat::Idml, ExportFormat::Epub]);

    let with_designcraft = process::output_plan(&[OutputFormat::DesignCraft, OutputFormat::PDF]);
    assert!(with_designcraft.keep_designcraft);
    assert_eq!(with_designcraft.exports, vec![ExportFormat::Pdf]);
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
fn standalone_xml_validation_runs_in_process_without_journal_or_article_json() {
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
    if mardok_core::config::get_config_dir_path().join("jats-1.1-schema.toml").is_file() {
        assert_eq!(result["report"]["complete"], true);
    } else {
        assert_eq!(result["outcome"], "failed");
        assert!(result["report"]["error"].as_str().is_some_and(|e| !e.is_empty()));
    }
    session.path = Some(xml);
    session.dirty = false;
    assert!(session.why_disabled("mardok.structure").is_none());
}
