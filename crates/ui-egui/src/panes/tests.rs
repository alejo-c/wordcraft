use super::Pane;
use super::nav::nav_headings;
use craft::ui::patterns::dock::{PanePlace, PaneRequest};
use craft::ui::runtime::env::PaneEdge;
use egui::vec2;

/// #1902: Clipboard Delete returns focus to the document like paste does.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn clipboard_delete_returns_focus_to_the_document() {
    use egui_kittest::kittest::Queryable;

    let mut app = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("Hello")), crate::Services::default());
    app.run("select.all", serde_json::json!({})).unwrap();
    app.run("edit.copy", serde_json::json!({})).unwrap();
    assert_eq!(app.session.clip_history.items().len(), 1);
    app.run("edit.clipboardPane", serde_json::json!({"value": true})).unwrap();
    let mut h = pane_harness(app);
    // Focus the button for real: a bare accesskit click leaves egui focus empty, and an
    // unrelated chrome-click helper would hand focus to the canvas on its own.
    h.get_by_label("Delete").focus();
    h.run_steps(2);
    assert!(!h.state().canvas.focused(&h.ctx), "the button has the keyboard");
    h.get_by_label("Delete").click();
    h.run_steps(4);
    assert!(h.state().canvas.focused(&h.ctx), "Delete returns focus to the document");
    assert!(h.state().session.clip_history.items().is_empty(), "the item was deleted");
}

fn pane_harness(app: crate::WordApp) -> egui_kittest::Harness<'static, crate::WordApp> {
    let mut h = crate::test_harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
        |ui, app: &mut crate::WordApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        app,
    );
    h.run_steps(4);
    h
}

/// Every pane's body fits a pane at its narrowest body width: button rows wrap and fields narrow. Restrict
/// Editing shows its style list and password fields.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn pane_bodies_fit_the_narrowest_pane() {
    let mut app = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("Hello")), crate::Services::default());
    app.run("select.all", serde_json::json!({})).unwrap();
    app.run("edit.copy", serde_json::json!({})).unwrap();
    app.restrict =
        crate::restrict_pane::RestrictPane { open: true, formatting: true, show_styles: true, editing: true, asking: true, ..Default::default() };
    let panes = [
        Pane::Navigation,
        Pane::Clipboard,
        Pane::Styles,
        Pane::StyleInspector,
        Pane::Accessibility,
        Pane::AltText,
        Pane::FormatShape,
        Pane::RestrictEditing,
        Pane::Comments,
    ];

    let widths = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = widths.clone();
    let mut fonts = false;
    let mut h = crate::test_harness::builder().with_size(egui::vec2(400.0, 1200.0)).build_ui_state(
        move |ui, app: &mut crate::WordApp| {
            // Fonts take effect the frame after they are installed.
            if !fonts {
                crate::app::fonts::install_ui_fonts(ui.ctx(), crate::i18n::Lang::EN);
                fonts = true;
                return;
            }
            // `size.pane.least` is only the dock's drag floor (S-L268), not what a body can wrap to: a body must fit
            // the narrowest pane a person actually gets, 200 pt less the 10 pt body margins and the frame's strokes.
            let least = 178.0;
            let mut row = Vec::new();
            for pane in panes {
                let width = ui
                    .allocate_ui_with_layout(vec2(least, 1200.0), egui::Layout::top_down(egui::Align::Min), |ui| {
                        ui.set_max_width(least);
                        super::pane_body(app, ui, pane);
                        ui.min_rect().width()
                    })
                    .inner;
                row.push((pane, width, least));
            }
            *seen.borrow_mut() = row;
        },
        app,
    );
    h.run_steps(3);
    let widths = widths.borrow();
    assert_eq!(widths.len(), panes.len());
    let wide: Vec<_> = widths.iter().filter(|(_, width, least)| *width > *least + 0.5).collect();
    assert!(wide.is_empty(), "wider than the pane: {wide:?}");
}

/// A pane other than Styles floated from its menu comes back floating, at the same rect, after
/// a restart; junk in `panePlaces` reads as the defaults (#1756).
#[test]
fn a_floated_pane_floats_again_after_a_restart() {
    let mut app = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("")), crate::Services::default());
    app.run("view.navigationPane", serde_json::json!({"value": true})).unwrap();
    let rect = egui::Rect::from_min_size(egui::pos2(30.0, 40.0), vec2(320.0, 400.0));
    super::apply(&mut app, PaneRequest::Place(Pane::Navigation, PanePlace::Floating), false);
    super::apply(&mut app, PaneRequest::FloatRect(Pane::Navigation, rect), false);
    super::apply(&mut app, PaneRequest::Minimize(Pane::Navigation, true), false);
    let state = super::pane_state(&app, Pane::Navigation, false);
    assert_eq!((state.place, state.float_rect, state.minimized), (PanePlace::Floating, Some(rect), true));

    let saved = serde_json::to_vec(&app.prefs()).unwrap();
    let mut next = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
    next.apply_prefs(serde_json::from_slice(&saved).unwrap());
    let state = super::pane_state(&next, Pane::Navigation, false);
    assert_eq!((state.place, state.float_rect, state.minimized), (PanePlace::Floating, Some(rect), true));
    assert_eq!(super::pane_state(&next, Pane::Clipboard, false), Pane::Clipboard.default_state(), "other panes keep their defaults");

    let mut junk = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
    junk.apply_prefs(
        serde_json::from_str(
            r#"{"panePlaces": {"navigation": {"dock": "top", "float": [1, "x", 3, 4]}, "clipboard": 7, "nope": {}}, "navPane": true}"#,
        )
        .unwrap(),
    );
    assert_eq!(super::pane_state(&junk, Pane::Navigation, false), Pane::Navigation.default_state(), "junk reads as the default");
    assert!(junk.session.view.nav_pane, "the rest of the file still loads");
    let mut odd = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::new()), crate::Services::default());
    odd.apply_prefs(serde_json::from_str(r#"{"panePlaces": [1, 2], "navPane": true}"#).unwrap());
    assert!(odd.ui.pane_places.is_empty() && odd.session.view.nav_pane);
}

/// `ui.paneDock` docks or floats any pane and reads its place, as the pane's menu does
/// (#1756); Styles goes through `view.stylesPaneDock`; junk is refused and changes nothing.
#[test]
fn pane_dock_command_docks_floats_and_reads_each_pane() {
    use serde_json::json;
    let mut app = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("")), crate::Services::default());
    assert_eq!(app.run("ui.paneDock", json!({"pane": "navigation"})).unwrap(), json!({"pane": "navigation", "dock": "left"}));
    assert_eq!(app.run("ui.paneDock", json!({"pane": "comments"})).unwrap(), json!({"pane": "comments", "dock": "right"}));
    assert_eq!(app.run("ui.paneDock", json!({"pane": "navigation", "dock": "float"})).unwrap()["dock"], "float");
    assert_eq!(super::pane_state(&app, Pane::Navigation, false).place, PanePlace::Floating);
    app.run("ui.paneDock", json!({"pane": "comments", "dock": "left"})).unwrap();
    assert_eq!(super::pane_state(&app, Pane::Comments, false).place, PanePlace::Docked(PaneEdge::Start));
    assert_eq!(app.run("ui.paneDock", json!({"pane": "styles", "dock": "float"})).unwrap(), json!({"pane": "styles", "dock": "float"}));
    assert_eq!(app.session.view.styles_pane_dock, wordcraft_engine::StylesPaneDock::Floating);
    assert!(!app.ui.pane_places.contains_key("styles"), "Styles keeps its place in the view state");
    for junk in [
        json!({}),
        json!({"pane": "nope", "dock": "left"}),
        json!({"pane": 3}),
        json!({"pane": "navigation", "dock": "top"}),
        json!({"pane": "navigation", "dock": 1}),
        json!({"pane": "navigation", "dock": null}),
        json!({"pane": "comments", "before": "comments"}),
        json!({"pane": "comments", "before": 7}),
    ] {
        assert!(app.run("ui.paneDock", junk.clone()).is_err(), "{junk}");
    }
    assert_eq!(super::pane_state(&app, Pane::Navigation, false).place, PanePlace::Floating, "junk changed nothing");
}

/// Explicit `left` / `right` stay on the physical window sides in an Arabic (RTL) interface;
/// defaults flip with the reading start. Covers `ui.paneDock` and `view.stylesPaneDock`.
#[test]
fn pane_dock_left_and_right_are_physical_in_rtl() {
    use serde_json::json;
    let arabic = crate::i18n::fixture_lang("ar", "\tHome\tالرئيسية\n");
    crate::i18n::apply_language(arabic);
    let mut app = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("")), crate::Services::default());
    // Navigation's default is the logical Start edge, which is the physical right until set.
    assert_eq!(super::pane_state(&app, Pane::Navigation, true).place, PanePlace::Docked(PaneEdge::Start));
    assert_eq!(app.run("ui.paneDock", json!({"pane": "navigation"})).unwrap()["dock"], "right");
    // Explicit left stays physical left (the End edge here) and is reported as left.
    assert_eq!(app.run("ui.paneDock", json!({"pane": "navigation", "dock": "left"})).unwrap()["dock"], "left");
    assert_eq!(super::pane_state(&app, Pane::Navigation, true).place, PanePlace::Docked(PaneEdge::End));
    assert_eq!(app.run("ui.paneDock", json!({"pane": "navigation"})).unwrap()["dock"], "left");
    assert_eq!(app.run("ui.paneDock", json!({"pane": "comments", "dock": "right"})).unwrap()["dock"], "right");
    assert_eq!(super::pane_state(&app, Pane::Comments, true).place, PanePlace::Docked(PaneEdge::Start));
    // Styles through view.stylesPaneDock — same physical contract.
    assert_eq!(app.run("view.stylesPaneDock", json!({"dock": "left"})).unwrap()["dock"], "left");
    assert_eq!(super::pane_state(&app, Pane::Styles, true).place, PanePlace::Docked(PaneEdge::End));
    assert_eq!(app.run("view.stylesPaneDock", json!({"dock": "right"})).unwrap()["dock"], "right");
    assert_eq!(super::pane_state(&app, Pane::Styles, true).place, PanePlace::Docked(PaneEdge::Start));
    // A pane area request (Dock Left menu / drag) saves the physical side its edge is on.
    super::apply(&mut app, PaneRequest::Place(Pane::Clipboard, PanePlace::Docked(PaneEdge::End)), true);
    assert_eq!(app.ui.pane_places.get("clipboard").and_then(|p| p.dock), Some(super::SavedDock::Left));
    assert_eq!(super::pane_state(&app, Pane::Clipboard, true).place, PanePlace::Docked(PaneEdge::End));
    // A top or bottom request is refused.
    super::apply(&mut app, PaneRequest::Place(Pane::Clipboard, PanePlace::Docked(PaneEdge::Top)), true);
    assert_eq!(app.ui.pane_places.get("clipboard").and_then(|p| p.dock), Some(super::SavedDock::Left));
    crate::i18n::apply_language(crate::i18n::Lang::EN);
}

/// #3032: Delete is greyed out for built-in styles in the Styles pane (the engine refuses
/// them — `crates/engine/src/cmd/para.rs`), while custom styles keep it enabled.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn built_in_styles_grey_out_delete_in_the_styles_pane() {
    use egui_kittest::kittest::{NodeT, Queryable};

    /// Draw only the pane, so each style name labels exactly one node — the ribbon's Styles
    /// gallery shows the same names — right-click the row, and report whether its Delete is
    /// greyed out.
    fn delete_is_disabled(style: &str) -> bool {
        let mut app = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("Hello")), crate::Services::default());
        app.run("styles.create", serde_json::json!({"name": "Callout"})).unwrap();
        // Fonts take effect the frame after they are set, so the first frame only installs them.
        let mut fonts = false;
        let mut h = crate::test_harness::builder().with_size(egui::vec2(400.0, 1200.0)).build_ui_state(
            |ui, app: &mut crate::WordApp| {
                if !fonts {
                    crate::app::fonts::install_ui_fonts(ui.ctx(), crate::i18n::Lang::EN);
                    fonts = true;
                    return;
                }
                super::styles(app, ui);
            },
            app,
        );
        h.run_steps(4);
        // The list owns its scroll and shows 18 rows (`max_rows`), so a row below them is not in the tree
        // until the list is scrolled to it: wheel over the list, as a person does.
        let over_list = h.get_by_label("Manage Styles…").rect().center() + egui::vec2(0.0, 120.0);
        h.event(egui::Event::PointerMoved(over_list));
        h.run_steps(1);
        for _ in 0..40 {
            if h.query_by_label(style).is_some() {
                break;
            }
            h.event(egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: egui::vec2(0.0, -120.0),
                phase: egui::TouchPhase::Move,
                modifiers: Default::default(),
                source: egui::MouseWheelSource::Unknown,
            });
            h.run_steps(2);
        }
        h.get_by_label(style).click_secondary();
        h.run_steps(3);
        h.get_by_label("Delete").accesskit_node().is_disabled()
    }
    assert!(delete_is_disabled("Normal"), "the built-in style's Delete is greyed out");
    assert!(!delete_is_disabled("Callout"), "the custom style's Delete stays enabled");
}

/// #3382: a long comment's card in the Comments pane stops at its capped height, so its buttons
/// and the card after it stay in view.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn a_long_comment_card_keeps_its_buttons_and_the_next_card_in_view() {
    use egui_kittest::kittest::Queryable;

    let mut app = crate::WordApp::new(
        wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("Alpha paragraph one.\n\nBeta paragraph two.")),
        crate::Services::default(),
    );
    app.run("select.text", serde_json::json!({"text": "Alpha"})).unwrap();
    let long = (1..=200).map(|i| format!("Line {i}")).collect::<Vec<_>>().join("\n");
    app.run("review.newComment", serde_json::json!({"text": long})).unwrap();
    app.run("select.text", serde_json::json!({"text": "Beta"})).unwrap();
    app.run("review.newComment", serde_json::json!({"text": "Short note."})).unwrap();
    app.run("view.commentsPane", serde_json::json!({"value": true})).unwrap();
    let h = pane_harness(app);
    let mut go_to: Vec<egui::Rect> = h.get_all_by_label("Go to").map(|n| n.rect()).collect();
    go_to.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
    assert_eq!(go_to.len(), 2, "one Go to button per card");
    let screen = h.ctx.content_rect();
    assert!(go_to.iter().all(|r| screen.contains_rect(*r)), "both cards' buttons are in view: {go_to:?} in {screen:?}");
    assert!(go_to[1].min.y > go_to[0].max.y, "the second card sits below the first: {go_to:?}");
}

/// #7906: the Comments pane's comment and reply fields wrap their text, so a long comment or reply shows on as many
/// lines as it needs, up to the ten-line cap (#3382), and Enter starts a new line in them.
#[cfg(not(target_arch = "wasm32"))]
mod comment_wrapping {
    use egui::accesskit::Role;
    use egui_kittest::kittest::Queryable;

    type H = egui_kittest::Harness<'static, crate::WordApp>;

    /// A sentence of comment text, longer than one line of the pane.
    const SENTENCE: &str = "This comment is long enough to need more than one line of the Comments pane. ";

    /// A window whose paragraphs carry one comment each, with `texts`, and the Comments pane open. Each frame hands the
    /// runtime the app's input first, as the app's driver does. The window is tall enough to show every card.
    fn pane(texts: &[String]) -> H {
        let words = ["Alpha", "Beta", "Gamma", "Delta"];
        let body = words.iter().map(|w| format!("{w} paragraph.")).collect::<Vec<_>>().join("\n\n");
        let mut app = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text(&body)), crate::Services::default());
        for (word, text) in words.iter().zip(texts) {
            app.run("select.text", serde_json::json!({"text": word})).unwrap();
            app.run("review.newComment", serde_json::json!({"text": text})).unwrap();
        }
        app.run("view.commentsPane", serde_json::json!({"value": true})).unwrap();
        let mut h = crate::test_harness::builder().with_size(egui::vec2(1440.0, 1600.0)).build_ui_state(
            |ui, app: &mut crate::WordApp| {
                let ctx = ui.ctx().clone();
                app.logic(&ctx);
                app.ui(ui);
            },
            app,
        );
        crate::test_harness::frames(&mut h, 6);
        h
    }

    /// The rects of the pane's fields named `label`, top to bottom.
    fn fields(h: &H, label: &str) -> Vec<egui::Rect> {
        let mut rects: Vec<egui::Rect> = [Role::TextInput, Role::MultilineTextInput]
            .into_iter()
            .flat_map(|role| h.query_all_by_role_and_label(role, label).map(|n| n.rect()).collect::<Vec<_>>())
            .collect();
        rects.sort_by(|a, b| a.min.y.total_cmp(&b.min.y));
        rects
    }

    /// A primary click at `at`: press and release a frame apart, then frames to settle.
    fn click_at(h: &mut H, at: egui::Pos2) {
        h.event(egui::Event::PointerMoved(at));
        for pressed in [true, false] {
            h.event(egui::Event::PointerButton { pos: at, button: egui::PointerButton::Primary, pressed, modifiers: egui::Modifiers::NONE });
            crate::test_harness::frame(h);
        }
        crate::test_harness::frames(h, 3);
    }

    /// A press and release of `key`, then frames to settle.
    fn press_key(h: &mut H, key: egui::Key) {
        for pressed in [true, false] {
            h.event(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers: egui::Modifiers::NONE });
        }
        crate::test_harness::frames(h, 4);
    }

    /// Types `text` into the field that has the keyboard.
    fn type_text(h: &mut H, text: &str) {
        h.event(egui::Event::Text(text.into()));
        crate::test_harness::frames(h, 4);
    }

    /// The box of the pane's field named `label` that holds `text`, and the boxes of the lines (`TextRun`s) its text is
    /// laid out in. A line outside the field's box is out of sight until the field scrolls to it.
    fn field_lines(h: &H, label: &str, text: &str) -> (egui::Rect, Vec<egui::Rect>) {
        let field = [Role::TextInput, Role::MultilineTextInput]
            .into_iter()
            .find_map(|role| h.query_all_by_role_and_label(role, label).find(|n| n.value().as_deref() == Some(text)))
            .unwrap_or_else(|| panic!("no {label} field holds {text:?}"));
        let lines = field.query_all_by_role(Role::TextRun).map(|line| line.rect()).collect();
        (field.rect(), lines)
    }

    /// Whether `line` lies inside the field's box `field`.
    fn in_sight(field: egui::Rect, line: egui::Rect) -> bool {
        line.top() >= field.top() - 0.5 && line.bottom() <= field.bottom() + 0.5
    }

    /// A long comment shows every line in its field, which grows past a short comment's to hold them; a longer one
    /// shows ten lines, and the rest of its text scrolls inside the field.
    #[test]
    fn a_long_comment_shows_every_line_up_to_the_cap() {
        let (short, long, capped) = ("Short note.".to_owned(), SENTENCE.repeat(3), SENTENCE.repeat(30));
        let h = pane(&[short.clone(), long.clone(), capped.clone()]);
        let (short_field, _) = field_lines(&h, "Comment", &short);
        let (field, lines) = field_lines(&h, "Comment", &long);
        assert!(lines.len() > 2, "a long comment wraps onto several lines: {lines:?}");
        assert!(lines.iter().all(|line| in_sight(field, *line)), "every line of it is in sight: {field:?} {lines:?}");
        assert!(field.height() > short_field.height(), "its field is taller than a short comment's: {short_field:?} {field:?}");
        let (field, lines) = field_lines(&h, "Comment", &capped);
        let shown = lines.iter().filter(|line| in_sight(field, **line)).count();
        assert_eq!(shown, crate::panes::comments::COMMENT_ROWS, "a longer comment shows ten lines: {field:?}");
        assert!(lines.len() > shown, "and the rest of it scrolls inside the field");
    }

    /// A long reply shows every line in its field as it is typed: the field grows with the text.
    #[test]
    fn a_long_reply_shows_every_line_as_it_is_typed() {
        let mut h = pane(&["Short note.".to_owned()]);
        let reply = h.get_by_role_and_label(Role::Button, "Reply").rect().center();
        click_at(&mut h, reply);
        let typed = SENTENCE.repeat(3);
        type_text(&mut h, &typed);
        let (field, lines) = field_lines(&h, "Reply", &typed);
        assert!(lines.len() > 2, "the reply wraps onto several lines: {lines:?}");
        assert!(lines.iter().all(|line| in_sight(field, *line)), "every line of it is in sight: {field:?} {lines:?}");
    }

    /// Enter starts a new line in a comment's field and writes nothing; leaving the field writes the edit, both lines,
    /// as one undo step.
    #[test]
    fn enter_starts_a_new_line_in_a_comment_and_leaving_writes_it_once() {
        let mut h = pane(&["Parent comment.".to_owned()]);
        let depth = h.state().session.undo_depth();
        let field = fields(&h, "Comment").first().map(|r| r.center()).expect("the comment's field");
        click_at(&mut h, field);
        press_key(&mut h, egui::Key::End);
        type_text(&mut h, " Edited.");
        press_key(&mut h, egui::Key::Enter);
        type_text(&mut h, "Second line.");
        assert_eq!(h.state().session.undo_depth(), depth, "nothing is written while the comment is typed, Enter included");
        let page = h.state().canvas.page_rects().next().map(|(_, r)| r.center()).expect("a page is shown");
        click_at(&mut h, page);
        let doc = &h.state().session.doc;
        let text = doc.comments.values().next().map(|c| doc.plain_text(wordcraft_doc::StoryRef::Part(c.part))).unwrap_or_default();
        assert_eq!(text, "Parent comment. Edited.\nSecond line.", "leaving the field wrote both lines");
        assert_eq!(h.state().session.undo_depth(), depth + 1, "as one undo step");
    }
}

/// Numbered headings are listed with the number they show, and numbered body paragraphs in
/// the same list still count (#3418).
#[test]
fn headings_show_their_list_numbers() {
    use std::sync::Arc;
    use wordcraft_doc::props::NumRef;
    use wordcraft_doc::{CharProps, Document, ListKind, Paragraph, para_block};
    let mut doc = Document::new();
    let num = Arc::make_mut(&mut doc.numbering).add_list(ListKind::Legal);
    let para = |text: &str, style: &str, level: Option<u8>| {
        let mut p = Paragraph::with_text(text, CharProps::default()).styled(style);
        p.props.numbering = level.map(|level| NumRef { num, level });
        para_block(p)
    };
    doc.body = vec![
        para("Intro", "Heading1", Some(0)),
        para("Scope", "Heading2", Some(1)),
        para("A numbered body paragraph", "Normal", Some(1)),
        para("Terms", "Heading2", Some(1)),
        para("Method", "Heading1", Some(0)),
        para("Appendix", "Heading1", None),
    ];
    let texts: Vec<String> = nav_headings(&doc).into_iter().map(|(_, _, t)| t).collect();
    assert_eq!(texts, ["1. Intro", "1.1. Scope", "1.3. Terms", "2. Method", "Appendix"]);
}

/// The Styles pane's three-dots options menu offers "Import Custom Paragraph Styles…", which
/// browses for a file and imports its custom paragraph styles and their configuration.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn styles_pane_options_menu_imports_custom_paragraph_styles() {
    use craft::host::{AppInfo, Host, PickKind, Picked, ScriptedFiles};
    use egui_kittest::kittest::{NodeT, Queryable};
    use std::sync::Arc;
    use wordcraft_doc::props::{CharProps, ParaProps, Rgb, TextColor};
    use wordcraft_doc::styles::{Style, StyleKind};

    let mut source = wordcraft_doc::Document::new();
    Arc::make_mut(&mut source.styles).upsert(Style {
        id: "Aside".into(),
        name: "Aside".into(),
        kind: StyleKind::Paragraph,
        based_on: Some("Normal".into()),
        para: ParaProps { indent_left: Some(28.0), space_before: Some(12.0), ..Default::default() },
        chr: CharProps { italic: Some(true), size: Some(11.0), color: Some(TextColor::Rgb(Rgb(0x33, 0x44, 0x55))), ..Default::default() },
        quick: true,
        ..Default::default()
    });
    let dir = std::env::temp_dir().join(format!("wordcraft-styles-pane-import-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("Styles.docx");
    wordcraft_engine::io::save_path(&file, &source).unwrap();

    let files = Arc::new(ScriptedFiles::held());
    let host = Host::builder(AppInfo { id: "wordcraft-test", name: "WordCraft", version: "0" }).files(files.clone()).build();
    let mut app = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("Hello")), crate::Services::default())
        .with_host(Arc::new(host));
    app.run("view.stylesPane", serde_json::json!({"value": true})).unwrap();
    let mut h = crate::test_harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_eframe(|_| app);
    h.run_steps(4);

    // Open the Styles pane's three-dots options menu ("More actions") and click the import entry.
    let more = h.get_all_by_label("More actions").max_by(|a, b| a.rect().right().total_cmp(&b.rect().right())).expect("Styles pane options button");
    more.click();
    h.run_steps(3);
    let item = h.get_by_label("Import Custom Paragraph Styles…");
    assert!(!item.accesskit_node().is_disabled());
    item.click();
    h.run_steps(3);

    let req = files.requests().pop().expect("file picker opened");
    assert_eq!(req.kind, PickKind::Open);
    assert_eq!(req.purpose, "styles");
    assert!(req.filters.iter().flat_map(|f| f.extensions.iter()).any(|ext| ext == "docx"));

    files.answer(Picked::Paths(vec![file]));
    h.run_steps(4);

    let imported = h.state().session.doc.styles.get("Aside").expect("custom paragraph style imported");
    assert_eq!(imported.para.indent_left, Some(28.0));
    assert_eq!(imported.para.space_before, Some(12.0));
    assert_eq!(imported.chr.italic, Some(true));
    assert_eq!(imported.chr.size, Some(11.0));
    assert!(h.query_by_label("Aside").is_some(), "imported style appears in the Styles pane");

    // Read-only protection disables the import option in the Styles pane menu.
    h.state_mut().run("review.restrict", serde_json::json!({"mode": "readOnly"})).unwrap();
    h.run_steps(3);
    let more = h.get_all_by_label("More actions").max_by(|a, b| a.rect().right().total_cmp(&b.rect().right())).expect("Styles pane options button");
    more.click();
    h.run_steps(3);
    assert!(h.get_by_label("Import Custom Paragraph Styles…").accesskit_node().is_disabled());

    // Other panes (such as Comments) do not show the Styles import item in their options menu.
    h.state_mut().run("view.stylesPane", serde_json::json!({"value": false})).unwrap();
    h.state_mut().run("view.commentsPane", serde_json::json!({"value": true})).unwrap();
    h.run_steps(4);
    let more = h.get_all_by_label("More actions").max_by(|a, b| a.rect().right().total_cmp(&b.rect().right())).expect("Comments pane options button");
    more.click();
    h.run_steps(3);
    assert!(h.query_by_label("Import Custom Paragraph Styles…").is_none());

    let _ = std::fs::remove_dir_all(&dir);
}

/// Right-clicking a style in the Styles pane opens its context menu without applying the style,
/// while a primary click applies it.
#[test]
#[cfg(not(target_arch = "wasm32"))]
fn right_clicking_a_style_in_styles_pane_opens_its_menu_without_applying_it() {
    use egui_kittest::kittest::Queryable;

    let app = crate::WordApp::new(wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("Hello")), crate::Services::default());
    let mut fonts = false;
    let mut h = crate::test_harness::builder().with_size(egui::vec2(400.0, 1200.0)).build_ui_state(
        |ui, app: &mut crate::WordApp| {
            if !fonts {
                crate::app::fonts::install_ui_fonts(ui.ctx(), crate::i18n::Lang::EN);
                fonts = true;
                return;
            }
            super::styles(app, ui);
        },
        app,
    );
    h.run_steps(4);
    let undo_before = h.state().session.undo_depth();
    let style_at_caret = |app: &crate::WordApp| {
        wordcraft_engine::cmd::format::state(&app.session).get("style").and_then(serde_json::Value::as_str).unwrap_or_default().to_string()
    };
    assert_eq!(style_at_caret(h.state()), "Normal");

    let over_list = h.get_by_label("Manage Styles…").rect().center() + egui::vec2(0.0, 120.0);
    h.event(egui::Event::PointerMoved(over_list));
    h.run_steps(1);
    for _ in 0..40 {
        if h.query_by_label("Heading 1").is_some() {
            break;
        }
        h.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -120.0),
            phase: egui::TouchPhase::Move,
            modifiers: Default::default(),
            source: egui::MouseWheelSource::Unknown,
        });
        h.run_steps(2);
    }

    h.get_by_label("Heading 1").click_secondary();
    h.run_steps(3);
    assert!(h.query_by_label("Modify…").is_some(), "right-clicking a style opens its context menu");
    assert_eq!(style_at_caret(h.state()), "Normal", "right-clicking must not apply the style");
    assert_eq!(h.state().session.undo_depth(), undo_before, "right-clicking leaves no undo step");

    h.key_press(egui::Key::Escape);
    h.run_steps(3);
    h.get_by_label("Heading 1").click();
    h.run_steps(3);
    assert_eq!(style_at_caret(h.state()), "Heading1", "primary click applies the style");
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn navigation_search_enter_steps_through_matches_and_escape_hides_pane() {
    use egui_kittest::kittest::Queryable;

    let app = crate::WordApp::new(
        wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("Kilns fire clay. Kilns cool. Kilns rest.")),
        crate::Services::default(),
    );
    let mut h = pane_harness(app);
    let send_key = |h: &mut egui_kittest::Harness<'static, crate::WordApp>, key, modifiers| {
        for pressed in [true, false] {
            h.event(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
        }
        crate::test_harness::frames(h, 4);
    };

    send_key(&mut h, egui::Key::F, egui::Modifiers::COMMAND);
    assert!(h.state().session.view.nav_pane);
    assert!(h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search document").is_focused());

    h.event(egui::Event::Text("Kilns".into()));
    crate::test_harness::frames(&mut h, 4);
    let results = h.state().session.find.results.clone();
    assert_eq!(results.len(), 3);
    assert_eq!((h.state().session.sel.anchor.clone(), h.state().session.sel.focus.clone()), results[0]);

    send_key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!((h.state().session.sel.anchor.clone(), h.state().session.sel.focus.clone()), results[1]);
    assert!(h.state().session.view.nav_pane);
    assert!(h.get_by_role_and_label(egui::accesskit::Role::TextInput, "Search document").is_focused());

    send_key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!((h.state().session.sel.anchor.clone(), h.state().session.sel.focus.clone()), results[2]);

    send_key(&mut h, egui::Key::Enter, egui::Modifiers::NONE);
    assert_eq!((h.state().session.sel.anchor.clone(), h.state().session.sel.focus.clone()), results[0]);

    send_key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!h.state().session.view.nav_pane);
    assert!(h.state().canvas.focused(&h.ctx));
    assert_eq!((h.state().session.sel.anchor.clone(), h.state().session.sel.focus.clone()), results[0]);

    let qid = h.state().window_id("nav_query");
    h.ctx.data_mut(|d| d.insert_temp(qid, String::new()));
    h.state_mut().run("select.collapse", serde_json::json!({})).unwrap();
    send_key(&mut h, egui::Key::F, egui::Modifiers::COMMAND);
    assert!(h.state().session.view.nav_pane);
    send_key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!h.state().session.view.nav_pane);
    assert!(h.state().canvas.focused(&h.ctx));
}

#[test]
#[cfg(not(target_arch = "wasm32"))]
fn navigation_escape_from_results_hides_pane_without_leaving_full_screen() {
    use egui_kittest::kittest::Queryable;

    let mut app = crate::WordApp::new(
        wordcraft_engine::Session::new(wordcraft_doc::Document::from_text("Kilns fire clay. Kilns cool.")),
        crate::Services::default(),
    );
    app.run("view.fullScreen", serde_json::json!({"value": true})).unwrap();
    let mut h = pane_harness(app);
    let send_key = |h: &mut egui_kittest::Harness<'static, crate::WordApp>, key, modifiers| {
        for pressed in [true, false] {
            h.event(egui::Event::Key { key, physical_key: None, pressed, repeat: false, modifiers });
        }
        crate::test_harness::frames(h, 4);
    };

    send_key(&mut h, egui::Key::F, egui::Modifiers::COMMAND);
    h.event(egui::Event::Text("Kilns".into()));
    crate::test_harness::frames(&mut h, 4);
    assert!(h.state().session.view.nav_pane);
    assert!(h.state().session.view.full_screen);

    h.get_by_role_and_label(egui::accesskit::Role::List, "Results").focus();
    crate::test_harness::frames(&mut h, 3);
    send_key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(!h.state().session.view.nav_pane);
    assert!(h.state().canvas.focused(&h.ctx));
    assert!(h.state().session.view.full_screen);

    h.state_mut().run("view.navigationPane", serde_json::json!({"value": true})).unwrap();
    crate::test_harness::frames(&mut h, 4);
    let ctx = h.ctx.clone();
    h.state_mut().canvas.focus_page(&ctx);
    crate::test_harness::frames(&mut h, 3);
    send_key(&mut h, egui::Key::Escape, egui::Modifiers::NONE);
    assert!(h.state().session.view.nav_pane);
}
