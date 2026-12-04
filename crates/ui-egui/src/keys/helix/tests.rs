use super::*;
use crate::prefs::Prefs;
use crate::{Services, WordApp};
use wordcraft_doc::Document;
use wordcraft_engine::Session;

fn set_clipboard(app: &mut WordApp, text: &str) {
    app.clipboard_published = true;
    app.session.clipboard_text = text.into();
    let doc = Document::from_text(text);
    app.session.clipboard = Some(wordcraft_doc::edit::Fragment { blocks: doc.body.iter().map(|b| (**b).clone()).collect(), ..Default::default() });
}

fn native(app: &mut WordApp, key: Key, modifiers: Modifiers) {
    let id = match key {
        Key::ArrowLeft => "caret.left",
        Key::ArrowRight => "caret.right",
        Key::ArrowUp => "caret.up",
        Key::ArrowDown => "caret.down",
        Key::Home => "caret.home",
        Key::End => "caret.end",
        Key::Enter => "text.newParagraph",
        Key::Backspace => "text.backspace",
        Key::Delete => "text.delete",
        Key::Tab => "text.tab",
        Key::V if modifiers.command => "edit.paste",
        _ => return,
    };
    let _ = app.run(id, json!({}));
}

fn frame(app: &mut WordApp, events: Vec<Event>) {
    let ctx = egui::Context::default();
    let paste_release = events.iter().any(|e| matches!(e, Event::Key { key: Key::V, pressed: false, .. }))
        && events.iter().any(|e| matches!(e, Event::ModifiersChanged(m) if m.command))
        && !events.iter().any(|e| matches!(e, Event::Key { key: Key::V, pressed: true, .. }));
    let mut output = ctx.run_ui(egui::RawInput { events, ..Default::default() }, |ui| {
        let events = ui.input(|i| i.events.clone());
        let kept = super::filter_events(app, &events);
        ui.ctx().input_mut(|i| i.events = kept.clone());
        for event in kept {
            match event {
                Event::Text(text) => {
                    if app.canvas.helix.mode == Mode::Insert {
                        super::join_insert(app);
                    }
                    let _ = app.run("text.insert", json!({"text": text}));
                }
                Event::Ime(egui::ImeEvent::Commit(text)) => {
                    let _ = app.run("text.insert", json!({"text": text}));
                }
                Event::Key { key: Key::E, pressed: true, modifiers, .. } if modifiers.command => {
                    let _ = app.run("para.alignCenter", json!({}));
                }
                Event::Key { key: Key::F, pressed: true, modifiers, .. } if modifiers.command => {
                    let _ = app.run("view.navigationPane", json!({"value": true}));
                }
                Event::Key { key, pressed: true, modifiers, .. } => native(app, key, modifiers),
                Event::Key { key: Key::V, pressed: false, .. } if paste_release => {
                    let _ = app.run("edit.paste", json!({}));
                }
                _ => {}
            }
            super::after_event(app);
        }
    });
    output.textures_delta.clear();
}

fn app(text: &str) -> WordApp {
    let mut app = WordApp::new(Session::new(Document::from_text(text)), Services::default());
    app.helix_config = Some(config::Config::default());
    app.session.prefs.autocorrect.enabled = false;
    app.run("caret.docStart", json!({})).unwrap();
    app.run("ui.helix", json!({"value": true})).unwrap();
    app
}

fn press(key: Key, modifiers: Modifiers) -> Event {
    Event::Key { key, physical_key: None, pressed: true, repeat: false, modifiers }
}

fn text(app: &mut WordApp, text: &str) {
    frame(app, text.chars().map(|c| Event::Text(c.to_string())).collect());
}

fn body(app: &WordApp) -> String {
    app.session.doc.plain_text(wordcraft_doc::StoryRef::Body).trim_end_matches('\n').to_string()
}

fn configured(text: &str, config: &str) -> WordApp {
    let mut app = app(text);
    app.helix_config = Some(config.parse().unwrap());
    app
}

#[test]
fn view_alignment_preserves_selection_and_uses_committed_keys() {
    let mut a = app("one\ntwo\nthree");
    text(&mut a, "vj");
    let before = a.session.sel.clone();
    let revision = a.session.rev();
    for (key, committed, align) in
        [(Key::T, "t", egui::Align::Min), (Key::Z, "z", egui::Align::Center), (Key::M, "m", egui::Align::Center), (Key::B, "b", egui::Align::Max)]
    {
        frame(&mut a, vec![press(Key::Z, Modifiers::NONE), Event::Text("z".into())]);
        frame(&mut a, vec![press(key, Modifiers::NONE), Event::Text(committed.into())]);
        assert_eq!(a.canvas.helix_align.take(), Some(align));
        assert_eq!(a.session.sel, before);
        assert_eq!(a.session.rev(), revision);
        assert_eq!(a.canvas.helix.mode, Mode::Select);
    }
    text(&mut a, "z");
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(a.session.sel, before);
    assert_eq!(a.canvas.helix.mode, Mode::Select);
}

#[test]
fn pointer_repositioning_keeps_the_mode_caret() {
    let mut a = app("first\nsecond");
    for mode in [Mode::Normal, Mode::Select, Mode::Insert] {
        set_mode(&mut a, mode).unwrap();
        frame(
            &mut a,
            vec![Event::PointerButton { pos: egui::Pos2::ZERO, button: egui::PointerButton::Primary, pressed: true, modifiers: Modifiers::NONE }],
        );
        a.run("caret.set", json!({"pos": wordcraft_doc::Pos::body(1, 0)})).unwrap();
        assert_eq!(a.canvas.helix.mode, mode);
        assert_eq!(block_caret(&a), mode != Mode::Insert);
    }
}

#[test]
fn helix_editor_reads_line_display_settings() {
    let a = configured("text", "[editor]\ncursorline = true\nline-number = 'absolute'");
    let config = a.helix_config.as_ref().unwrap();
    assert!(config.cursorline);
    assert!(config.absolute_line_numbers);
}

#[test]
fn custom_movements_arrays_counts_and_modes_override_defaults() {
    let mut a = configured(
        "one two three",
        r#"
[keys.normal]
h = "move_char_right"
w = ["ensure_selections_forward", "move_next_word_start", "move_char_right"]
"-" = "goto_line_start"
[keys.select]
h = "extend_char_right"
"#,
    );
    text(&mut a, "2h");
    assert_eq!(a.session.selected_text(), "e");
    text(&mut a, "-");
    assert_eq!(a.session.selected_text(), "o");
    text(&mut a, "w");
    assert_eq!(a.session.selected_text(), "t");
    text(&mut a, "vh");
    assert_eq!(a.session.selected_text(), "tw");
    assert_eq!(body(&a), "one two three");
}

#[test]
fn custom_nested_maps_merge_with_default_goto_bindings() {
    let mut a = configured("ABC DEF", "[keys.normal]\ng = { u = 'switch_to_lowercase' }");
    text(&mut a, "gu");
    assert_eq!(body(&a), "aBC DEF");
    text(&mut a, "gl");
    assert_eq!(a.session.selected_text(), "F");
    text(&mut a, "gg");
    assert_eq!(a.session.selected_text(), "a");
}

#[test]
fn insert_jk_sequence_and_failed_prefix_preserve_typed_text_and_undo() {
    let mut a = configured("abc", "[keys.insert]\nj = { k = 'normal_mode' }");
    text(&mut a, "i");
    text(&mut a, "j");
    assert_eq!(body(&a), "abc");
    text(&mut a, "x");
    assert_eq!(body(&a), "jxabc");
    text(&mut a, "jk");
    assert_eq!(a.canvas.helix.mode, Mode::Normal);
    assert_eq!(body(&a), "jxabc");
    text(&mut a, "u");
    assert_eq!(body(&a), "abc");
}

#[test]
fn insert_arrows_stay_native_and_normal_keys_use_committed_text() {
    let mut a = configured("abcd", "[keys.normal]\nL = 'move_char_right'\n'*' = 'move_char_right'\n[keys.insert]\nleft = 'no_op'");
    frame(&mut a, vec![press(Key::L, Modifiers::NONE), Event::Text("L".into())]);
    assert_eq!(a.session.selected_text(), "b");
    frame(&mut a, vec![press(Key::Num8, Modifiers::SHIFT), Event::Text("*".into())]);
    assert_eq!(a.session.selected_text(), "c");
    text(&mut a, "i");
    frame(&mut a, vec![press(Key::ArrowLeft, Modifiers::NONE)]);
    text(&mut a, "Z");
    assert_eq!(body(&a), "aZbcd");
}

#[test]
fn clipboard_mappings_use_host_clipboard_and_honor_none() {
    let mut a =
        configured("abc", "[editor]\nclipboard-provider = 'wayland'\n[keys.normal]\np = ':clipboard-paste-after'\nR = ':clipboard-paste-replace'");
    set_clipboard(&mut a, "XYZ");
    text(&mut a, "p");
    assert_eq!(body(&a), "aXYZbc");
    assert_eq!(a.session.selected_text(), "XYZ");
    set_clipboard(&mut a, "Q");
    text(&mut a, "R");
    assert_eq!(body(&a), "aQbc");
    a.helix_config = Some("[editor]\nclipboard-provider = 'none'".parse().unwrap());
    text(&mut a, " p");
    assert_eq!(body(&a), "aQbc");
    assert!(a.status.as_ref().is_some_and(|s| s.text.contains("disabled")));
}

#[test]
fn built_in_system_paste_keeps_its_existing_cursor_selection() {
    let mut a = app("abc");
    set_clipboard(&mut a, "XYZ");
    text(&mut a, " p");
    assert_eq!(body(&a), "aXYZbc");
    assert_eq!(a.session.selected_text(), "Z");
}

#[test]
fn unsupported_sequences_and_custom_clipboard_commands_do_not_partially_edit() {
    for config in [
        "[keys.normal]\nd = ['delete_selection', ':sh false']",
        "[editor.clipboard-provider.custom]\nyank = { command = 'anything' }\n[keys.normal]\nd = ['delete_selection', ':clipboard-yank']",
    ] {
        let mut a = configured("abc", config);
        text(&mut a, "d");
        assert_eq!(body(&a), "abc");
        assert!(a.status.is_some());
    }
}

#[test]
fn custom_scroll_bindings_preserve_selection_and_accumulate_counts() {
    let mut a = configured("one two three", "[keys.normal]\nC-y = 'scroll_up'\nC-e = 'scroll_down'");
    let selection = a.session.sel.clone();
    a.canvas.view.zoom = 1.0;
    frame(&mut a, vec![press(Key::E, Modifiers::CTRL)]);
    let first = a.canvas.view.offset.1;
    assert!(first > 0.0);
    text(&mut a, "2");
    frame(&mut a, vec![press(Key::E, Modifiers::CTRL)]);
    assert_eq!(a.canvas.view.offset.1, first * 3.0);
    text(&mut a, "4");
    frame(&mut a, vec![press(Key::Y, Modifiers::CTRL)]);
    assert_eq!(a.canvas.view.offset.1, 0.0);
    assert_eq!(a.session.sel, selection);
    assert!(!a.canvas.scroll_to_caret);
}

#[test]
fn normal_control_keys_page_and_scroll() {
    let mut a = app(&"Paragraph text.\n".repeat(100));
    let before = a.session.sel.clone();
    frame(&mut a, vec![press(Key::E, Modifiers::CTRL)]);
    assert!(a.canvas.view.offset.1 > 0.0);
    assert_eq!(a.session.sel, before);
    frame(&mut a, vec![press(Key::F, Modifiers::CTRL)]);
    assert!(a.session.sel.focus.path > before.focus.path);
    assert!(!a.session.view.nav_pane);
}

#[test]
fn smooth_scroll_plugin_bindings_use_native_movements_and_peek_stays_unsupported() {
    let document = "Paragraph text.\n".repeat(100);
    let mut a = configured(
        &document,
        "[keys.normal]\nC-d = ':half-page-down-smooth'\nC-u = ':half-page-up-smooth'\nC-f = ':page-down-smooth'\nC-b = ':page-up-smooth'\nA-d = ':peek-toggle'",
    );
    let start = a.session.sel.focus.clone();
    frame(&mut a, vec![press(Key::D, Modifiers::CTRL)]);
    assert!(a.session.sel.focus.path > start.path);
    let half_down = a.session.sel.focus.clone();
    frame(&mut a, vec![press(Key::U, Modifiers::CTRL)]);
    assert!(a.session.sel.focus.path < half_down.path);
    let before_page_down = a.session.sel.focus.clone();
    frame(&mut a, vec![press(Key::F, Modifiers::CTRL)]);
    assert!(a.session.sel.focus.path > before_page_down.path);
    let page_down = a.session.sel.focus.clone();
    frame(&mut a, vec![press(Key::B, Modifiers::CTRL)]);
    assert!(a.session.sel.focus.path < page_down.path);

    let selection = a.session.sel.clone();
    let text = body(&a);
    frame(&mut a, vec![press(Key::D, Modifiers::ALT)]);
    assert_eq!(a.session.sel, selection);
    assert_eq!(body(&a), text);
    assert!(a.status.as_ref().is_some_and(|status| status.text.contains("Unsupported")));
}

#[test]
fn insert_shortcuts_use_wordcraft_even_with_conflicting_helix_bindings() {
    let mut a = configured("one two three", "[keys.insert]\nC-e = 'scroll_down'\nC-f = 'page_down'");
    text(&mut a, "i");
    let scroll = a.canvas.view.offset.1;
    let native = Modifiers::COMMAND | if cfg!(target_os = "macos") { Modifiers::MAC_CMD } else { Modifiers::CTRL };
    frame(&mut a, vec![press(Key::E, native)]);
    let p = a.session.doc.para_at(&a.session.sel.focus).unwrap();
    assert_eq!(p.props.align, Some(wordcraft_doc::props::Align::Center));
    assert_eq!(a.canvas.view.offset.1, scroll);
    frame(&mut a, vec![press(Key::F, native)]);
    assert!(a.session.view.nav_pane);
    assert_eq!(a.canvas.helix.mode, Mode::Insert);
}

#[test]
fn pending_insert_prefix_flushes_on_focus_loss_and_custom_escape_collapses() {
    let mut a = configured("abc", "[keys.insert]\nj = { k = 'normal_mode' }\n[keys.normal]\nesc = ['keep_primary_selection', 'collapse_selection']");
    text(&mut a, "ij");
    frame(&mut a, vec![Event::WindowFocused(false)]);
    assert_eq!(body(&a), "jabc");
    assert!(a.canvas.helix.custom_prefix.is_empty());
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    text(&mut a, "vl");
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(a.session.selected_text().chars().count(), 1);
}

#[test]
fn modified_custom_keys_and_escape_arrays_run_before_default_handlers() {
    let mut a =
        configured("abc", "[keys.normal]\nC-h = 'move_char_right'\nC-H = 'move_char_right'\nesc = ['keep_primary_selection', 'collapse_selection']");
    frame(&mut a, vec![press(Key::H, Modifiers::CTRL)]);
    assert_eq!(a.session.selected_text(), "b");
    frame(&mut a, vec![press(Key::H, Modifiers::CTRL | Modifiers::SHIFT)]);
    assert_eq!(a.session.selected_text(), "c");
    text(&mut a, "ggvl");
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(a.canvas.helix.mode, Mode::Normal);
}

#[test]
fn normal_insert_select_and_escape_do_not_type_command_keys() {
    let mut a = app("abcd");
    frame(&mut a, vec![press(Key::L, Modifiers::NONE), Event::Text("l".into())]);
    assert_eq!(a.session.selected_text(), "b");
    frame(&mut a, vec![press(Key::I, Modifiers::NONE), Event::Text("i".into()), Event::Text("Z".into())]);
    assert_eq!(body(&a), "aZbcd");
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(a.session.selected_text(), "Z");
    text(&mut a, "vl");
    assert_eq!(a.canvas.helix.mode.name(), "select");
    assert_eq!(a.session.selected_text(), "Zb");
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(a.canvas.helix.mode.name(), "normal");
    assert_eq!(a.session.selected_text(), "Zb");
    assert_eq!(body(&a), "aZbcd");
}

#[test]
fn select_mode_v_release_does_not_reuse_paste_modifiers() {
    for physical_key in [None, Some(Key::V)] {
        for split in [false, true].into_iter().filter(|split| !split || physical_key.is_some()) {
            for alt in [false, true] {
                let mut a = app("abcd");
                set_clipboard(&mut a, "clipboard");
                let revision = a.session.rev();
                for mode in [Mode::Select, Mode::Normal] {
                    let modifiers = Modifiers { ctrl: true, command: true, alt, ..Default::default() };
                    frame(&mut a, vec![Event::ModifiersChanged(modifiers), Event::ModifiersChanged(Modifiers::NONE)]);
                    let key = Event::Key { key: Key::V, physical_key, pressed: true, repeat: false, modifiers: Modifiers::NONE };
                    if split {
                        frame(&mut a, vec![key]);
                        frame(&mut a, vec![Event::Text("v".into())]);
                    } else {
                        frame(&mut a, vec![key, Event::Text("v".into())]);
                    }
                    frame(&mut a, vec![Event::Key { key: Key::V, physical_key, pressed: false, repeat: false, modifiers: Modifiers::NONE }]);
                    assert_eq!(a.canvas.helix.mode, mode);
                    assert_eq!(body(&a), "abcd");
                    assert_eq!(a.session.selected_text(), "a");
                    assert_eq!(a.session.rev(), revision);
                    assert!(a.dialog_host.is_empty());
                }
            }
        }
    }
}

#[test]
fn modal_mode_keeps_native_paste_release_without_a_press() {
    let mut a = app("abcd");
    set_clipboard(&mut a, "XYZ");
    frame(
        &mut a,
        vec![
            Event::ModifiersChanged(Modifiers { ctrl: true, command: true, ..Default::default() }),
            Event::ModifiersChanged(Modifiers::NONE),
            Event::Key { key: Key::V, physical_key: Some(Key::V), pressed: false, repeat: false, modifiers: Modifiers::NONE },
        ],
    );
    assert_eq!(body(&a), "XYZbcd");
}

#[test]
fn counted_goto_and_character_find_sequences_work_across_frames() {
    let mut a = app("abcd\nefgh");
    text(&mut a, "2");
    text(&mut a, "l");
    assert_eq!(a.session.selected_text(), "c");
    text(&mut a, "gg");
    assert_eq!(a.session.selected_text(), "a");
    text(&mut a, "2gg");
    assert_eq!(a.session.selected_text(), "e");
    text(&mut a, "ggf");
    text(&mut a, "g");
    assert_eq!(a.session.selected_text(), "abcd\nefg");
    assert_eq!(body(&a), "abcd\nefgh");
}

#[test]
fn delete_yanks_and_paste_reads_the_latest_system_clipboard() {
    let mut a = app("abcd");
    set_clipboard(&mut a, "");
    text(&mut a, "y");
    assert_eq!(body(&a), "abcd");
    assert_eq!(a.session.clipboard_text, "a");
    a.session.clipboard_text = "external".into();
    text(&mut a, "d");
    assert_eq!(body(&a), "bcd");
    assert_eq!(a.session.clipboard_text, "a");
    assert_eq!(a.session.clipboard.as_ref().map(|f| f.clipboard_text()), Some("a".to_string()), "the copy is our own fragment");
    text(&mut a, "p");
    assert_eq!(body(&a), "bacd", "{:?}", a.status.as_ref().map(|s| &s.text));
    text(&mut a, "u");
    assert_eq!(body(&a), "bcd");
    text(&mut a, "u");
    assert_eq!(body(&a), "abcd");
    text(&mut a, "U");
    assert_eq!(body(&a), "bcd");
    set_clipboard(&mut a, "XYZ");
    text(&mut a, "p");
    assert_eq!(body(&a), "bXYZcd");
    assert_eq!(a.session.selected_text(), "XYZ");
}

#[test]
fn default_and_remapped_pastes_use_system_clipboard_without_a_prior_yank() {
    for (key, command, expected) in [("p", "paste_after", "aXYZbc"), ("P", "paste_before", "XYZabc"), ("R", "replace_with_yanked", "XYZbc")] {
        for custom in [false, true] {
            let mut a = if custom { configured("abc", &format!("[keys.normal]\nz = '{command}'")) } else { app("abc") };
            set_clipboard(&mut a, "XYZ");
            text(&mut a, if custom { "z" } else { key });
            assert_eq!(body(&a), expected);
            assert_eq!(a.session.selected_text(), "XYZ");
            assert_eq!(a.canvas.helix.mode, Mode::Normal);
        }
    }
}

#[test]
fn disabled_clipboard_prevents_partial_default_clipboard_command_arrays() {
    for command in ["yank", "delete_selection", "change_selection", "paste_after", "paste_before", "replace_with_yanked"] {
        let mut a = configured("ABC", &format!("[editor]\nclipboard-provider = 'none'\n[keys.normal]\nz = ['switch_case', '{command}']"));
        text(&mut a, "z");
        assert_eq!(body(&a), "ABC");
        assert_eq!(a.canvas.helix.mode, Mode::Normal);
        assert!(a.status.as_ref().is_some_and(|s| s.text.contains("disabled")));
    }
}

#[test]
fn changing_selection_enters_insert_and_protected_edits_are_refused() {
    let mut a = app("abcd");
    text(&mut a, "vlc");
    assert_eq!(body(&a), "cd");
    assert_eq!(a.canvas.helix.mode.name(), "insert");
    text(&mut a, "XY");
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(body(&a), "XYcd");
    a.session.doc.settings.protection = Some("readOnly".into());
    text(&mut a, "d");
    assert_eq!(body(&a), "XYcd");
}

#[test]
fn open_lines_and_append_use_existing_edit_commands() {
    let mut a = app("one\ntwo");
    text(&mut a, "O");
    text(&mut a, "new");
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(body(&a), "new\none\ntwo");
    text(&mut a, "ggo");
    text(&mut a, "below");
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(body(&a), "new\nbelow\none\ntwo");
}

#[test]
fn open_lines_and_append_at_paragraph_end_stay_on_current_paragraph() {
    let mut a = app("first\nsecond\nthird");
    text(&mut a, "jgll");
    assert_eq!(wordcraft_engine::cmd::helix::cursor(&a.session), wordcraft_doc::Pos::body(1, 6));
    text(&mut a, "o");
    text(&mut a, "below");
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(body(&a), "first\nsecond\nbelow\nthird");

    let mut b = app("first\nsecond\nthird");
    text(&mut b, "jgll");
    text(&mut b, "O");
    text(&mut b, "above");
    frame(&mut b, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(body(&b), "first\nabove\nsecond\nthird");

    let mut c = app("first\n\nthird");
    text(&mut c, "j");
    assert_eq!(wordcraft_engine::cmd::helix::cursor(&c.session), wordcraft_doc::Pos::body(1, 0));
    text(&mut c, "o");
    text(&mut c, "below");
    frame(&mut c, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(body(&c), "first\n\nbelow\nthird");

    let mut d = app("first\nsecond\nthird");
    text(&mut d, "jx");
    text(&mut d, "o");
    text(&mut d, "below");
    frame(&mut d, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(body(&d), "first\nsecond\nbelow\nthird");

    let mut e = app("first\nsecond\nthird");
    text(&mut e, "jgll");
    text(&mut e, "A");
    text(&mut e, "!");
    frame(&mut e, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(body(&e), "first\nsecond!\nthird");
}

#[test]
fn disabled_mode_keeps_standard_typing_and_prefs_round_trip() {
    let mut a = app("abcd");
    let prefs: Prefs = serde_json::from_value(serde_json::to_value(a.prefs()).unwrap()).unwrap();
    assert!(prefs.helix_editing);
    assert!(a.run("ui.helixMode", json!({"mode": "invalid"})).is_err());
    assert!(a.run("ui.helix", json!({"value": "yes"})).is_err());
    a.run("ui.helix", json!({"value": false})).unwrap();
    frame(&mut a, vec![Event::Text("Z".into())]);
    assert!(body(&a).contains('Z'));
    assert!(!a.ui.helix_editing);
}

#[test]
fn normal_mode_suppresses_ime_mutations_and_escape_cancels_pending_keys() {
    let mut a = app("abcd");
    frame(&mut a, vec![Event::Ime(egui::ImeEvent::Commit("Z".into()))]);
    assert_eq!(body(&a), "abcd");
    text(&mut a, "f");
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    text(&mut a, "l");
    assert_eq!(a.session.selected_text(), "b");
    assert!(a.canvas.helix.pending.is_none());
}

#[test]
fn change_and_insert_edits_share_one_undo_checkpoint_until_escape() {
    let mut a = app("abcd");
    text(&mut a, "cXY");
    frame(&mut a, vec![press(Key::Enter, Modifiers::NONE)]);
    text(&mut a, "Z");
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(body(&a), "XY\nZbcd");
    text(&mut a, "u");
    assert_eq!(body(&a), "abcd");
    text(&mut a, "U");
    assert_eq!(body(&a), "XY\nZbcd");
}

#[test]
fn shifted_symbols_and_text_objects_do_not_become_counts_or_insertions() {
    let mut a = app("one two");
    frame(&mut a, vec![press(Key::Num5, Modifiers::SHIFT), Event::Text("%".into())]);
    assert_eq!(a.session.selected_text(), "one two");
    assert_eq!(a.canvas.helix.count, 0);
    text(&mut a, "ggmiw");
    assert_eq!(a.session.selected_text(), "one");
    text(&mut a, "maw");
    assert_eq!(a.session.selected_text(), "one ");
    assert_eq!(body(&a), "one two");
}

#[test]
fn helix_keys_leave_find_dialog_text_fields_alone() {
    let mut a = app("abcd");
    assert!(crate::dialogs::open(&mut a, "find", &json!({})).is_some());
    let mut h = crate::test_harness::builder().with_size(egui::vec2(1440.0, 900.0)).build_ui_state(
        |ui, app: &mut WordApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        a,
    );
    h.run_steps(4);
    h.input_mut().events.extend([press(Key::D, Modifiers::NONE), Event::Text("d".into())]);
    h.run_steps(2);
    assert_eq!(body(h.state()), "abcd");
    assert!(!h.state().dialog_host.is_empty(), "the Find dialog stays open");
}

#[test]
fn dot_repeats_the_whole_insert_and_keeps_each_repetition_undoable() {
    let mut a = app("abc");
    text(&mut a, "aXY");
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(body(&a), "aXYbc");
    text(&mut a, ".");
    assert_eq!(body(&a), "aXYXYbc");
    text(&mut a, "u");
    assert_eq!(body(&a), "aXYbc");
    text(&mut a, "u");
    assert_eq!(body(&a), "abc");
}

#[test]
fn command_letters_follow_typed_text_for_caps_lock_and_keyboard_layouts() {
    let mut a = app("abcd");
    text(&mut a, "2l");
    frame(&mut a, vec![press(Key::I, Modifiers::NONE), Event::Text("I".into()), Event::Text("Z".into())]);
    assert_eq!(body(&a), "Zabcd");
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    frame(&mut a, vec![press(Key::D, Modifiers::NONE), Event::Text("é".into())]);
    assert_eq!(body(&a), "Zabcd");
}

#[test]
fn alt_change_drops_shortcut_text_before_insert_mode_typing() {
    let mut a = app("abcd");
    frame(&mut a, vec![press(Key::C, Modifiers::ALT), Event::Text("c".into()), Event::Text("X".into())]);
    assert_eq!(body(&a), "Xbcd");
    assert_eq!(a.canvas.helix.mode.name(), "insert");
}

#[test]
fn physical_command_keys_wait_for_text_delivered_in_another_frame() {
    let mut a = app("abcd");
    frame(&mut a, vec![Event::Key { key: Key::D, physical_key: Some(Key::D), pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    assert_eq!(body(&a), "abcd");
    text(&mut a, "é");
    assert_eq!(body(&a), "abcd");
    frame(&mut a, vec![Event::Key { key: Key::I, physical_key: Some(Key::I), pressed: true, repeat: false, modifiers: Modifiers::NONE }]);
    text(&mut a, "iZ");
    assert_eq!(body(&a), "Zabcd");
}

#[test]
fn input_method_commits_follow_modal_bindings_before_insert_mode() {
    let mut a = app("abcd");
    frame(&mut a, vec![Event::Ime(egui::ImeEvent::Commit("l".into()))]);
    assert_eq!(a.session.selected_text(), "b");
    frame(&mut a, vec![Event::Ime(egui::ImeEvent::Commit("i".into()))]);
    frame(&mut a, vec![Event::Ime(egui::ImeEvent::Commit("Z".into()))]);
    assert_eq!(body(&a), "aZbcd");
    frame(&mut a, vec![press(Key::Escape, Modifiers::NONE)]);
    assert_eq!(a.session.selected_text(), "Z");
}

fn runtime_harness(text: &str) -> egui_kittest::Harness<'static, WordApp> {
    use craft::platform::clipboard::{Clipboard, MemoryClipboard};
    let mut a = app(text);
    a.session.dirty = false;
    let spec = || crate::test_harness::install_spec().clipboard(Clipboard::new(MemoryClipboard::default()));
    let mut h = crate::test_harness::builder_with(spec).with_size(egui::vec2(1440.0, 900.0)).with_step_dt(1.0 / 60.0).build_ui_state(
        |ui, app: &mut WordApp| {
            let ctx = ui.ctx().clone();
            app.logic(&ctx);
            app.ui(ui);
        },
        a,
    );
    let ctx = h.ctx.clone();
    h.state_mut().canvas.focus_page(&ctx);
    for _ in 0..8 {
        crate::test_harness::frame(&mut h);
        if h.state().canvas.focused(&ctx) {
            break;
        }
    }
    assert!(h.state().canvas.focused(&ctx), "the canvas must hold focus for Helix runtime tests");
    h
}

fn runtime_batch(h: &mut egui_kittest::Harness<'static, WordApp>, events: Vec<Event>) {
    h.input_mut().events.extend(events);
    crate::test_harness::frame(h);
}

fn runtime_tap_char(h: &mut egui_kittest::Harness<'static, WordApp>, key: Key, text: &str) {
    runtime_batch(
        h,
        vec![
            Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: Modifiers::NONE },
            Event::Text(text.into()),
            Event::Key { key, physical_key: Some(key), pressed: false, repeat: false, modifiers: Modifiers::NONE },
        ],
    );
}

#[test]
fn full_runtime_normal_movements_across_paragraphs_preserve_document_text() {
    let original = "First paragraph here.\nSecond paragraph here.\n\nFourth paragraph here.";
    let mut h = runtime_harness(original);
    let initial_rev = h.state().session.rev();
    assert!(!crate::mini_toolbar::visible(h.state()));

    runtime_tap_char(&mut h, Key::J, "j");
    assert_eq!(h.state().session.sel.focus.path, wordcraft_doc::Path(vec![1]));
    assert!(!crate::mini_toolbar::visible(h.state()));

    runtime_tap_char(&mut h, Key::J, "j");
    runtime_tap_char(&mut h, Key::J, "j");
    assert_eq!(h.state().session.sel.focus.path, wordcraft_doc::Path(vec![3]));

    runtime_tap_char(&mut h, Key::K, "k");
    runtime_tap_char(&mut h, Key::K, "k");
    runtime_tap_char(&mut h, Key::H, "h");
    runtime_tap_char(&mut h, Key::L, "l");
    runtime_tap_char(&mut h, Key::L, "l");
    runtime_tap_char(&mut h, Key::W, "w");
    runtime_tap_char(&mut h, Key::W, "w");
    runtime_tap_char(&mut h, Key::W, "w");
    runtime_tap_char(&mut h, Key::B, "b");
    runtime_tap_char(&mut h, Key::E, "e");
    runtime_tap_char(&mut h, Key::G, "g");
    runtime_tap_char(&mut h, Key::E, "e");
    runtime_tap_char(&mut h, Key::G, "g");
    runtime_tap_char(&mut h, Key::G, "g");
    assert_eq!(h.state().session.sel.anchor, wordcraft_doc::Pos::body(0, 0));

    for key in [Key::ArrowDown, Key::ArrowRight, Key::ArrowLeft, Key::ArrowUp, Key::End, Key::Home] {
        runtime_batch(
            &mut h,
            vec![
                Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: Modifiers::NONE },
                Event::Key { key, physical_key: Some(key), pressed: false, repeat: false, modifiers: Modifiers::NONE },
            ],
        );
    }

    let ctrl = Modifiers { ctrl: true, command: !cfg!(target_os = "macos"), ..Default::default() };
    for key in [Key::D, Key::U, Key::F, Key::B, Key::E] {
        runtime_batch(
            &mut h,
            vec![
                Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: ctrl },
                Event::Key { key, physical_key: Some(key), pressed: false, repeat: false, modifiers: ctrl },
            ],
        );
    }
    // Step one extra frame so any leaked framework shortcut would have fired via `run_fired`.
    crate::test_harness::frame(&mut h);

    assert_eq!(body(h.state()), original);
    assert_eq!(h.state().session.rev(), initial_rev);
    assert!(!h.state().session.dirty);
    assert!(!h.state().session.view.nav_pane);
    assert!(h.state().dialog_host.is_empty());
    assert!(!crate::mini_toolbar::visible(h.state()));
}

#[test]
fn full_runtime_normal_mode_suppresses_editing_keys_and_ime_deletions() {
    let original = "Alpha\nBeta\nGamma";
    let mut h = runtime_harness(original);
    let initial_rev = h.state().session.rev();

    runtime_tap_char(&mut h, Key::J, "j");
    for key in [Key::Backspace, Key::Delete, Key::Enter, Key::Tab] {
        runtime_batch(
            &mut h,
            vec![
                Event::Key { key, physical_key: Some(key), pressed: true, repeat: false, modifiers: Modifiers::NONE },
                Event::Key { key, physical_key: Some(key), pressed: false, repeat: false, modifiers: Modifiers::NONE },
            ],
        );
    }
    runtime_batch(
        &mut h,
        vec![
            Event::Ime(egui::ImeEvent::DeleteSurrounding { before_chars: 1, after_chars: 1 }),
            Event::Ime(egui::ImeEvent::DeleteSurroundingBytes { before_bytes: 1, after_bytes: 1 }),
            Event::Ime(egui::ImeEvent::Commit("j".into())),
        ],
    );
    crate::test_harness::frame(&mut h);

    assert_eq!(body(h.state()), original);
    assert_eq!(h.state().session.rev(), initial_rev);
    assert_eq!(h.state().session.sel.focus.path, wordcraft_doc::Path(vec![2]));
}

#[test]
fn full_runtime_insert_typing_escape_and_native_shortcuts_work() {
    let mut h = runtime_harness("Hello\nWorld");
    runtime_batch(
        &mut h,
        vec![
            Event::Key { key: Key::I, physical_key: Some(Key::I), pressed: true, repeat: false, modifiers: Modifiers::NONE },
            Event::Text("i".into()),
            Event::Key { key: Key::Z, physical_key: Some(Key::Z), pressed: true, repeat: false, modifiers: Modifiers::NONE },
            Event::Text("Z".into()),
        ],
    );
    assert_eq!(h.state().canvas.helix.mode, Mode::Insert);
    assert_eq!(body(h.state()), "ZHello\nWorld");

    let native = Modifiers::COMMAND | if cfg!(target_os = "macos") { Modifiers::MAC_CMD } else { Modifiers::CTRL };
    runtime_batch(
        &mut h,
        vec![
            Event::Key { key: Key::E, physical_key: Some(Key::E), pressed: true, repeat: false, modifiers: native },
            Event::Key { key: Key::E, physical_key: Some(Key::E), pressed: false, repeat: false, modifiers: native },
        ],
    );
    crate::test_harness::frame(&mut h);
    let p = h.state().session.doc.para_at(&h.state().session.sel.focus).unwrap();
    assert_eq!(p.props.align, Some(wordcraft_doc::props::Align::Center));

    runtime_batch(
        &mut h,
        vec![
            Event::Key { key: Key::Escape, physical_key: Some(Key::Escape), pressed: true, repeat: false, modifiers: Modifiers::NONE },
            Event::Key { key: Key::Escape, physical_key: Some(Key::Escape), pressed: false, repeat: false, modifiers: Modifiers::NONE },
        ],
    );
    assert_eq!(h.state().canvas.helix.mode, Mode::Normal);

    runtime_tap_char(&mut h, Key::J, "j");
    assert_eq!(body(h.state()), "ZHello\nWorld");
    assert_eq!(h.state().session.sel.focus.path, wordcraft_doc::Path(vec![1]));
}

#[test]
fn fallback_page_input_guard_prevents_normal_mode_mutations_without_raw_hook() {
    let original = "One\nTwo\nThree";
    let mut h = runtime_harness(original);
    let initial_rev = h.state().session.rev();

    // Bypass `test_harness::frame` (simulating a secondary viewport where `raw_input_hook` did not run).
    h.input_mut().events.extend([
        Event::Key { key: Key::J, physical_key: Some(Key::J), pressed: true, repeat: false, modifiers: Modifiers::NONE },
        Event::Text("j".into()),
        Event::Key { key: Key::J, physical_key: Some(Key::J), pressed: false, repeat: false, modifiers: Modifiers::NONE },
    ]);
    h.step();

    assert_eq!(body(h.state()), original);
    assert_eq!(h.state().session.rev(), initial_rev);
    assert_eq!(h.state().session.sel.focus.path, wordcraft_doc::Path(vec![1]));
    let before = wordcraft_engine::cmd::helix::cursor(&h.state().session);
    h.input_mut().events.push(Event::Key { key: Key::L, physical_key: Some(Key::L), pressed: true, repeat: false, modifiers: Modifiers::NONE });
    h.step();
    assert_eq!(wordcraft_engine::cmd::helix::cursor(&h.state().session), before);
    h.input_mut().events.push(Event::Text("l".into()));
    h.step();
    assert!(wordcraft_engine::cmd::helix::cursor(&h.state().session) > before);
    h.input_mut().events.extend([
        Event::Key { key: Key::L, physical_key: Some(Key::L), pressed: true, repeat: false, modifiers: Modifiers::NONE },
        Event::Text("h".into()),
    ]);
    h.step();
    assert_eq!(wordcraft_engine::cmd::helix::cursor(&h.state().session), before);
    assert_eq!(body(h.state()), original);
}

fn helix_caret_screen(h: &mut egui_kittest::Harness<'static, WordApp>) -> (f32, f32, egui::Rect) {
    let app = h.state_mut();
    let pos = wordcraft_engine::cmd::helix::cursor(&app.session);
    let layout = app.session.layout();
    let c = layout.caret_on(&pos, app.session.page_hint).expect("caret must exist on a page");
    let placed = app.canvas.shown.pages.iter().find(|p| p.page == c.page).expect("caret's page must be visible after alignment");
    let top_left = placed.to_screen(craft::behavior::kurbo::Point::new(f64::from(c.x), f64::from(c.top)));
    (top_left.y, c.height * placed.scale as f32, app.canvas.shown.view)
}

#[test]
fn full_runtime_view_alignment_scrolls_caret_to_top_center_and_bottom() {
    let text = (0..180).map(|i| format!("Line {i:03} with enough text for multi-page scrolling.")).collect::<Vec<_>>().join("\n");
    for web_layout in [false, true] {
        let mut h = runtime_harness(&text);
        if web_layout {
            h.state_mut().run("view.webLayout", json!({})).unwrap();
            for _ in 0..4 {
                crate::test_harness::frame(&mut h);
            }
        }
        // Move to a line near the middle of the document so top/centre/bottom all have scroll room.
        h.state_mut().run("caret.set", json!({"pos": wordcraft_doc::Pos::body(90, 0)})).unwrap();
        h.state_mut().run("select.helixCursor", json!({})).unwrap();
        for _ in 0..3 {
            crate::test_harness::frame(&mut h);
        }
        let sel_before = h.state().session.sel.clone();

        // zt: caret aligns with the top of the view.
        runtime_tap_char(&mut h, Key::Z, "z");
        runtime_tap_char(&mut h, Key::T, "t");
        crate::test_harness::frame(&mut h);
        let (y_top, h_top, view) = helix_caret_screen(&mut h);
        let off_top = h.state().canvas.view.offset.1;
        assert!((y_top - view.min.y).abs() <= 4.0, "zt should place caret near top (web={web_layout}, y={y_top}, view_top={})", view.min.y);

        // zz: caret aligns with the centre of the view.
        runtime_tap_char(&mut h, Key::Z, "z");
        runtime_tap_char(&mut h, Key::Z, "z");
        crate::test_harness::frame(&mut h);
        let (y_center, h_center, view) = helix_caret_screen(&mut h);
        let off_center = h.state().canvas.view.offset.1;
        let expected_center = view.min.y + (view.height() - h_center) * 0.5;
        assert!((y_center - expected_center).abs() <= 4.0, "zz should centre caret (web={web_layout}, y={y_center}, expected={expected_center})");
        assert!(off_top > off_center, "zt scrolls further down than zz (web={web_layout})");

        // zb: caret aligns with the bottom of the view.
        runtime_tap_char(&mut h, Key::Z, "z");
        runtime_tap_char(&mut h, Key::B, "b");
        crate::test_harness::frame(&mut h);
        let (y_bottom, h_bottom, view) = helix_caret_screen(&mut h);
        let off_bottom = h.state().canvas.view.offset.1;
        let expected_bottom = view.max.y - h_bottom;
        assert!(
            (y_bottom - expected_bottom).abs() <= 4.0,
            "zb should place caret near bottom (web={web_layout}, y={y_bottom}, expected={expected_bottom}, h_top={h_top})"
        );
        assert!(off_center > off_bottom, "zz scrolls further down than zb (web={web_layout})");

        // Scroll far away so the caret is off-screen, then zm brings it back to the centre.
        h.state_mut().canvas.view.offset.1 = 0.0;
        h.state_mut().canvas.scroll_to_caret = false;
        crate::test_harness::frame(&mut h);
        runtime_tap_char(&mut h, Key::Z, "z");
        runtime_tap_char(&mut h, Key::M, "m");
        crate::test_harness::frame(&mut h);
        let (y_mid, h_mid, view) = helix_caret_screen(&mut h);
        let expected_mid = view.min.y + (view.height() - h_mid) * 0.5;
        assert!(
            (y_mid - expected_mid).abs() <= 4.0,
            "zm should centre caret even from off-screen (web={web_layout}, y={y_mid}, expected={expected_mid})"
        );
        assert_eq!(h.state().session.sel, sel_before);
        assert!(h.state().canvas.helix_align.is_none());
    }
}

#[test]
fn full_runtime_custom_view_alignment_and_compound_bindings_scroll_view() {
    let text = (0..180).map(|i| format!("Paragraph {i:03} content.")).collect::<Vec<_>>().join("\n");
    let mut h = runtime_harness(&text);
    h.state_mut().helix_config = Some(
        r#"
[keys.normal]
"C-d" = ["half_page_down", "align_view_center"]
[keys.normal.z]
t = "align_view_top"
m = "align_view_middle"
b = "align_view_bottom"
"#
        .parse()
        .unwrap(),
    );
    h.state_mut().run("caret.set", json!({"pos": wordcraft_doc::Pos::body(80, 0)})).unwrap();
    h.state_mut().run("select.helixCursor", json!({})).unwrap();
    for _ in 0..3 {
        crate::test_harness::frame(&mut h);
    }

    // Custom [keys.normal.z] bindings: zt, zm (align_view_middle), zb.
    runtime_tap_char(&mut h, Key::Z, "z");
    runtime_tap_char(&mut h, Key::T, "t");
    crate::test_harness::frame(&mut h);
    let (y_top, _, view) = helix_caret_screen(&mut h);
    assert!((y_top - view.min.y).abs() <= 4.0, "custom zt should align top (y={y_top}, view_top={})", view.min.y);

    runtime_tap_char(&mut h, Key::Z, "z");
    runtime_tap_char(&mut h, Key::M, "m");
    crate::test_harness::frame(&mut h);
    let (y_mid, h_mid, view) = helix_caret_screen(&mut h);
    let expected_mid = view.min.y + (view.height() - h_mid) * 0.5;
    assert!((y_mid - expected_mid).abs() <= 4.0, "custom zm (align_view_middle) should centre (y={y_mid}, expected={expected_mid})");

    runtime_tap_char(&mut h, Key::Z, "z");
    runtime_tap_char(&mut h, Key::B, "b");
    crate::test_harness::frame(&mut h);
    let (y_bottom, h_bottom, view) = helix_caret_screen(&mut h);
    assert!((y_bottom - (view.max.y - h_bottom)).abs() <= 4.0, "custom zb should align bottom");

    // Compound binding: C-d moves half a page down AND centres the view without scroll_to_caret overriding it.
    let before_path = h.state().session.sel.focus.path.clone();
    let ctrl = Modifiers { ctrl: true, command: !cfg!(target_os = "macos"), ..Default::default() };
    runtime_batch(
        &mut h,
        vec![
            Event::Key { key: Key::D, physical_key: Some(Key::D), pressed: true, repeat: false, modifiers: ctrl },
            Event::Key { key: Key::D, physical_key: Some(Key::D), pressed: false, repeat: false, modifiers: ctrl },
        ],
    );
    crate::test_harness::frame(&mut h);
    assert!(h.state().session.sel.focus.path > before_path, "C-d should move down");
    let (y_cd, h_cd, view) = helix_caret_screen(&mut h);
    let expected_cd = view.min.y + (view.height() - h_cd) * 0.5;
    assert!((y_cd - expected_cd).abs() <= 4.0, "compound C-d + align_view_center should centre caret (y={y_cd}, expected={expected_cd})");

    // Built-in zj / zk scroll the view without moving the selection.
    let sel = h.state().session.sel.clone();
    let before_off = h.state().canvas.view.offset.1;
    runtime_tap_char(&mut h, Key::Z, "z");
    runtime_tap_char(&mut h, Key::J, "j");
    crate::test_harness::frame(&mut h);
    assert!(h.state().canvas.view.offset.1 > before_off, "zj should scroll down");
    let after_down = h.state().canvas.view.offset.1;
    runtime_tap_char(&mut h, Key::Z, "z");
    runtime_tap_char(&mut h, Key::K, "k");
    crate::test_harness::frame(&mut h);
    assert!(h.state().canvas.view.offset.1 < after_down, "zk should scroll up");
    assert_eq!(h.state().session.sel, sel);
}
