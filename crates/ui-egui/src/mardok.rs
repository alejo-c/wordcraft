use craft::behavior::dock::{Layout, Node, SplitSize};
use craft::behavior::{Axis, IconId};
use craft::keymap::CommandRef;
use craft::menu::{RibbonGroup, RibbonRow};
use craft::ui::buttons::{Button, IconButton};
use craft::ui::choice::Checkbox;
use craft::ui::contract::{Bind, Entry, Gap, Props as _, Scroll, Show as _, ShowContainer as _, SizeLimits};
use craft::ui::display::{Divider, Spinner, Text};
use craft::ui::docking::tree::FrameRules;
use craft::ui::docking::{SplitArea, SplitFramesCx as _};
use craft::ui::layout_components::{Row, Stack};
use craft::ui::pickers::Select;
use craft::ui::sections::Section;
use craft::ui::text::{SelectableText, TextField};
use serde_json::{Value, json};
use wordcraft_engine::mardok::FORMATS;

use crate::WordApp;

fn run(app: &mut WordApp, id: &str, params: Value) {
    if let Err(error) = app.run(id, params) {
        app.status(error);
    }
}

pub(crate) fn ribbon(row: &mut RibbonRow<'_>, app: &mut WordApp) {
    row.group(RibbonGroup::new("Mardok Article", tl!("Article"), IconId::new("export").into()), |ui| {
        Stack::new().gap(Gap::Tight).show(ui, |ui, _| {
            let journals = app.session.mardok.available_journals().to_vec();
            let current = app.session.mardok.settings.journal.clone();
            let entries: Vec<Entry<String>> = journals.into_iter().map(|journal| Entry::new(journal.clone(), journal)).collect();
            let placeholder = if entries.is_empty() { tl!("No journals found") } else { tl!("Journal acronym") };
            let picked = Select::new(tl!("Journal"), Bind::given(current.clone()), &entries)
                .id_salt("mardok-journal")
                .placeholder(placeholder)
                .enabled(!app.session.mardok.busy() && !entries.is_empty())
                .show(ui);
            if let Some(selected) = picked.value()
                && selected != &current
            {
                run(app, "mardok.settings", json!({"journal": selected}));
            }
            action(ui, app, "mardok.parse", "Parse Article");
            action(ui, app, "mardok.import", "Import Article…");
        });
    });
    row.group(RibbonGroup::new("Mardok Formats", tl!("Output Formats"), IconId::new("export").into()), |ui| {
        ui.add_enabled_ui(!app.session.mardok.busy(), |ui| {
            let mut formats = app.session.mardok.settings.formats.clone();
            let before = formats.clone();
            let mut all = FORMATS.iter().all(|f| formats.iter().any(|selected| selected == f));
            let old_all = all;
            Checkbox::new(Bind::bound(&mut all)).label(tl!("All")).show(ui);
            if all != old_all {
                formats = if all { FORMATS.iter().map(|f| (*f).to_owned()).collect() } else { Vec::new() };
            }
            for group in FORMATS.chunks(3) {
                Stack::new().gap(Gap::Tight).show(ui, |ui, _| {
                    for format in group {
                        let mut on = formats.iter().any(|f| f == format);
                        Checkbox::new(Bind::bound(&mut on)).label(tl!(format_label(format))).show(ui);
                        if on && !formats.iter().any(|f| f == format) {
                            formats.push((*format).to_owned());
                        } else if !on {
                            formats.retain(|f| f != format);
                        }
                    }
                });
            }
            if formats != before {
                run(app, "mardok.settings", json!({"formats": formats}));
            }
        });
    });
    row.group(RibbonGroup::new("Mardok Validation", tl!("Validation"), IconId::new("check").into()), |ui| {
        Stack::new().gap(Gap::Tight).show(ui, |ui, _| {
            action(ui, app, "mardok.semantic", "Validate Semantics");
            action(ui, app, "mardok.structure", "Validate Structure");
            action(ui, app, "mardok.references", "Validate References");
        });
        action(ui, app, "mardok.xml", "Validate XML File…");
    });
    row.group(RibbonGroup::new("Mardok Conversion", tl!("Conversion"), IconId::new("export").into()), |ui| {
        Stack::new().gap(Gap::Tight).show(ui, |ui, _| {
            action(ui, app, "mardok.toAsciiDoc", "DOCX to AsciiDoc…");
            action(ui, app, "mardok.toDocx", "AsciiDoc to DOCX…");
        });
    });
    row.group(RibbonGroup::new("Mardok Results", tl!("Results"), IconId::new("info").into()), |ui| {
        Button::command(CommandRef::with_params("mardok.panel", json!({"value": true}))).label(tl!("Logs")).show(ui);
    });
}

fn format_label(format: &str) -> &'static str {
    match format {
        "json" => "JSON",
        "html" => "HTML",
        "scielo-xml" => "SciELO XML",
        "scielo-markup" => "SciELO Markup",
        "designcraft" => "DesignCraft",
        "pdf" => "PDF",
        "idml" => "IDML",
        "epub" => "EPUB",
        "asciidoc" => "AsciiDoc",
        _ => "",
    }
}

fn action(ui: &mut egui::Ui, app: &WordApp, id: &str, label: &str) {
    let button = Button::command(CommandRef::new(id)).label(tl!(label).to_string());
    if let Some(reason) = app.session.why_disabled(id) {
        button.tooltip(tl!(reason)).show(ui);
    } else {
        button.show(ui);
    }
}

pub(crate) fn poll(app: &mut WordApp, ctx: &egui::Context) {
    if app.session.mardok.poll() {
        let outcome = app.session.mardok.outcome.as_deref().unwrap_or("completed");
        let message = format!("{}: {}", tl!("Mardok"), tl!(outcome));
        app.status(message.clone());
        crate::announce::say(app, message, ctx);
    }
    if app.session.mardok.busy() {
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }
}

pub(crate) fn show(app: &mut WordApp, ui: &mut egui::Ui, mut document: impl FnMut(&mut WordApp, &mut egui::Ui)) {
    if !app.session.mardok.open {
        document(app, ui);
        return;
    }
    let key = ui.scope_id().with("mardok-layout");
    let (mut layout, mut revision) = ui.ctx().data_mut(|data| data.get_temp::<(Layout<bool>, u128)>(key)).unwrap_or_else(|| {
        (Layout::new(Some(Node::split(Axis::Y, SplitSize::Ratio(2.0 / 3.0), Node::tabs(vec![false], 0), Node::tabs(vec![true], 0))), Vec::new()), 0)
    });
    let before = layout.clone();
    let limits = |_: &bool| SizeLimits::default();
    let stripless = |_: &bool| true;
    SplitArea::new(tl!("Document and Mardok"), Bind::bound(&mut layout), FrameRules::new(&limits).stripless(&stripless), revision)
        .id_salt("mardok-split")
        .divider_label(tl!("Resize Mardok Panel"))
        .show(ui, |ui, cx| {
            for (is_results, rect) in cx.group_frames::<bool>() {
                Stack::new().id_salt(is_results).fill().show_at(ui, rect, |ui, _| {
                    if is_results {
                        results(app, ui);
                    } else {
                        document(app, ui);
                    }
                });
            }
        });
    if layout != before {
        revision = revision.wrapping_add(1);
    }
    ui.ctx().data_mut(|data| data.insert_temp(key, (layout, revision)));
}

fn results(app: &mut WordApp, ui: &mut egui::Ui) {
    Row::new().show(ui, |ui, _| {
        Text::new(tl!("Logs")).show(ui);
        if app.session.mardok.busy() {
            Spinner::new().show(ui);
            Text::new(tl!("Running…")).show(ui);
        } else if let Some(outcome) = &app.session.mardok.outcome {
            Text::new(tl!(outcome).to_string()).show(ui);
            summary_counts(&app.session.mardok.report, ui);
        }
        if IconButton::new(IconId::new("wordcraft.close"))
            .label(tl!("Close Mardok Panel").to_string())
            .tooltip(tl!("Close Mardok Panel"))
            .show(ui)
            .clicked()
        {
            run(app, "mardok.panel", json!({"value": false}));
            app.canvas.focus_pending = true;
        }
    });
    Section::new(tl!("Mardok Settings")).initially_open(false).show(ui, |ui, _| settings(app, ui));
    if let Some(path) = &app.session.mardok.input {
        Text::new(format!("{}: {}", tl!("Input"), path.display())).show(ui);
    }
    if let Some(output) = app.session.mardok.report["output"].as_str() {
        Text::new(format!("{}: {output}", tl!("Converted file"))).show(ui);
    }
    if let Some(input) = app.session.mardok.article_input(app.session.path.as_deref())
        && !matches!(app.session.mardok.action.as_deref(), Some("toAsciiDoc" | "toDocx"))
        && !app.session.mardok.input.as_ref().is_some_and(|p| p.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml")))
    {
        if let Some(dir) = app.session.mardok.output_directory(input) {
            Text::new(format!("{}: {}", tl!("Output directory"), dir.display())).show(ui);
        }
        if app.session.mardok.article_json(input).is_none() {
            Text::new(tl!("No matching article JSON found. Parse with JSON output or choose the existing article directory in Settings.")).show(ui);
        }
    }
    Divider::horizontal().show(ui);
    let logs = app.session.mardok.read_logs();
    Stack::new().id_salt("mardok-logs").fill().scroll(Scroll::both().anchored_end()).show(ui, |ui, _| {
        if logs.is_empty() && !app.session.mardok.busy() {
            Text::new(tl!("Run a Mardok action to see its logs.")).show(ui);
        } else {
            SelectableText::new(tl!("Logs text"), &logs).mono().multiline().show(ui);
        }
    });
}

fn summary_counts(report: &Value, ui: &mut egui::Ui) {
    if report.is_null() {
        return;
    }
    let errors = report["errors"].as_u64().unwrap_or(0);
    let warnings = report["warnings"].as_u64().unwrap_or(0);
    if errors > 0 || warnings > 0 {
        Text::new(format!("{}: {errors}", tl!("Errors"))).show(ui);
        Text::new(format!("{}: {warnings}", tl!("Warnings"))).show(ui);
    }
    if report["truncated"] == true {
        Text::new(tl!("Output was truncated.")).show(ui);
    }
}

fn settings(app: &mut WordApp, ui: &mut egui::Ui) {
    ui.add_enabled_ui(!app.session.mardok.busy(), |ui| {
        let settings = &app.session.mardok.settings;
        let mut directory = settings.output_directory.as_ref().map(|p| p.to_string_lossy().into_owned()).unwrap_or_default();
        let before = directory.clone();
        TextField::new(tl!("Existing article output directory"), Bind::bound(&mut directory)).show(ui);
        Text::new(tl!("Parsing uses Mardok's production output directory. The directory override locates existing results for validation.")).show(ui);
        if directory != before {
            run(app, "mardok.settings", json!({"output_directory": directory}));
        }
    });
}

#[cfg(test)]
mod tests {
    use egui::accesskit::Role;
    use egui_kittest::kittest::{NodeT, Queryable};

    use super::*;

    #[test]
    fn import_picker_opens_from_the_keyboard_and_cancellation_preserves_unsaved_work() {
        use craft::host::{Host, Picked, ScriptedFiles};
        use std::sync::Arc;

        let files = Arc::new(ScriptedFiles::held());
        let host = Host::builder(crate::APP).files(files.clone()).build();
        let mut app =
            WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default()).with_host(Arc::new(host));
        app.run("text.insert", json!({"text": "Unsaved article"})).unwrap();
        app.run("mardok.settings", json!({"journal": "test"})).unwrap();
        app.run("ui.tab", json!({"tab": "Mardok"})).unwrap();
        let before = app.session.doc.clone();
        let mut harness = crate::test_harness::builder().with_size(egui::vec2(1600.0, 1000.0)).build_eframe(|_| app);
        harness.run_steps(4);
        let import = harness.get_by_role_and_label(Role::Button, "Import Article…");
        assert!(!import.accesskit_node().is_disabled());
        import.focus();
        harness.key_press(egui::Key::Enter);
        harness.run_steps(4);
        assert!(harness.state().file_dialog_open());
        files.answer(Picked::Cancelled);
        harness.run_steps(4);
        assert!(!harness.state().file_dialog_open());
        assert!(harness.state().session.doc.same_content(&before));
        assert!(harness.state().session.dirty);
        assert!(!harness.state().session.mardok.busy());
    }

    #[test]
    fn choosing_an_xml_file_preserves_the_edited_article_when_cancelled() {
        use craft::host::{Host, Picked, ScriptedFiles};
        use std::sync::Arc;

        let files = Arc::new(ScriptedFiles::held());
        let host = Host::builder(crate::APP).files(files.clone()).build();
        let mut app =
            WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default()).with_host(Arc::new(host));
        app.run("text.insert", json!({"text": "Unsaved article"})).unwrap();
        let before = app.session.doc.clone();
        assert_eq!(app.run("mardok.xml", json!({})).unwrap()["pending"], "mardokXml");
        assert!(app.file_dialog_open());
        files.answer(Picked::Cancelled);
        assert_eq!(app.poll_file_dialog().unwrap().unwrap()["cancelled"], true);
        assert!(app.session.doc.same_content(&before));
        assert!(app.session.dirty);
        assert!(!app.session.mardok.busy());
    }

    #[test]
    fn all_outputs_can_be_toggled_by_keyboard_and_individual_formats_remain_selectable() {
        let mut app = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("ui.tab", json!({"tab": "Mardok"})).unwrap();
        let mut harness = crate::test_harness::builder().with_size(egui::vec2(1600.0, 1000.0)).build_eframe(|_| app);
        harness.run_steps(4);
        harness.get_by_role_and_label(Role::CheckBox, "All").click();
        harness.run_steps(4);
        harness.get_by_role_and_label(Role::CheckBox, "All").focus();
        harness.key_press(egui::Key::Space);
        harness.run_steps(4);
        assert!(harness.state().session.mardok.settings.formats.is_empty());
        harness.get_by_role_and_label(Role::CheckBox, "AsciiDoc").focus();
        harness.key_press(egui::Key::Space);
        harness.run_steps(4);
        assert!(harness.state().session.mardok.settings.formats.iter().any(|f| f == "asciidoc"));
        assert!(harness.get_by_role_and_label(Role::Button, "Parse Article").accesskit_node().is_disabled());
    }

    #[test]
    fn conversion_pickers_open_by_keyboard_and_cancellation_preserves_unsaved_work() {
        use craft::host::{Host, Picked, ScriptedFiles};
        use std::sync::Arc;

        let files = Arc::new(ScriptedFiles::held());
        let host = Host::builder(crate::APP).files(files.clone()).build();
        let mut app =
            WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default()).with_host(Arc::new(host));
        app.run("text.insert", json!({"text": "Unsaved article"})).unwrap();
        app.run("mardok.settings", json!({"journal": "test", "formats": []})).unwrap();
        app.run("ui.tab", json!({"tab": "Mardok"})).unwrap();
        let before = app.session.doc.clone();
        let mut harness = crate::test_harness::builder().with_size(egui::vec2(1600.0, 1000.0)).build_eframe(|_| app);
        harness.run_steps(4);
        for label in ["DOCX to AsciiDoc…", "AsciiDoc to DOCX…"] {
            let button = harness.get_by_role_and_label(Role::Button, label);
            assert!(!button.accesskit_node().is_disabled());
            button.focus();
            harness.key_press(egui::Key::Enter);
            harness.run_steps(4);
            assert!(harness.state().file_dialog_open());
            files.answer(Picked::Cancelled);
            harness.run_steps(4);
            assert!(!harness.state().file_dialog_open());
            assert!(harness.state().session.doc.same_content(&before));
            assert!(harness.state().session.dirty);
            assert!(!harness.state().session.mardok.busy());
        }
    }

    #[test]
    fn deselecting_designcraft_and_pdf_in_the_ribbon_updates_selected_formats() {
        let mut app = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("ui.tab", json!({"tab": "Mardok"})).unwrap();
        let mut harness = crate::test_harness::builder().with_size(egui::vec2(1600.0, 1000.0)).build_eframe(|_| app);
        harness.run_steps(4);
        harness.get_by_role_and_label(Role::CheckBox, "DesignCraft").click();
        harness.run_steps(4);
        harness.get_by_role_and_label(Role::CheckBox, "PDF").click();
        harness.run_steps(4);
        let formats = &harness.state().session.mardok.settings.formats;
        assert!(!formats.iter().any(|f| f == "designcraft"));
        assert!(!formats.iter().any(|f| f == "pdf"));
        assert!(formats.iter().any(|f| f == "idml"));
        assert!(formats.iter().any(|f| f == "epub"));
    }

    #[test]
    fn journal_select_lists_discovered_acronyms_and_updates_settings_from_keyboard() {
        let mut app = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.session.mardok.set_journals(vec!["alpha".into(), "reus".into()]);
        app.run("ui.tab", json!({"tab": "Mardok"})).unwrap();
        let mut harness = crate::test_harness::builder().with_size(egui::vec2(1600.0, 1000.0)).build_eframe(|_| app);
        harness.run_steps(4);
        let select = harness.get_by_role_and_label(Role::ComboBox, "Journal");
        select.focus();
        harness.key_press(egui::Key::ArrowDown);
        harness.run_steps(4);
        assert_eq!(harness.state().session.mardok.settings.journal, "alpha");
        harness.key_press(egui::Key::ArrowDown);
        harness.run_steps(4);
        assert_eq!(harness.state().session.mardok.settings.journal, "reus");
    }

    #[test]
    fn the_bottom_panel_reads_temp_logs_and_closes_from_the_keyboard() {
        let mut app = WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
        app.run("mardok.panel", json!({"value": true})).unwrap();
        app.session.mardok.write_logs("[ERROR]\tMissing article title\n").unwrap();
        app.session.mardok.outcome = Some("completed with findings".into());
        app.session.mardok.report = json!({"complete": true, "errors": 1, "warnings": 0});
        let mut harness = crate::test_harness::builder().with_size(egui::vec2(1600.0, 1000.0)).build_eframe(|_| app);
        harness.run_steps(4);
        assert!(harness.query_by_label("Report").is_none());
        assert!(harness.state().session.mardok.read_logs().contains("Missing article title"));
        harness.get_by_role_and_label(Role::Button, "Close Mardok Panel").focus();
        harness.key_press(egui::Key::Enter);
        harness.run_steps(4);
        assert!(!harness.state().session.mardok.open);
        assert!(harness.state().session.mardok.log_path().is_some_and(|p| p.is_file()));
        assert!(harness.state().canvas.focused(&harness.ctx));
    }
}
