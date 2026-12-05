# Caret movement

- lr, crates/engine/src/cmd/caret.rs:112, collapses selections, handles visual movement, and enters adjacent visible equations across hidden deletions.
  - Uses: extend, bidi_para, visual_lr, logical_edge, into_equation, step_from_edge, apply.
  - Used by: caret.left and caret.right command specifications.
- into_equation, crates/engine/src/cmd/caret.rs:144, opens the visible equation beside the logical edge at the appropriate end.
  - Uses: document object lookup, equation::edit_at, MathPos.
  - Used by: lr when not extending or leaving an equation.
- hidden_deletion_edge, crates/engine/src/cmd/caret.rs:185, crosses consecutive hidden deleted runs before a grapheme step.
  - Uses: paragraph run ranges and deletion properties.
  - Used by: logical_edge.
- logical_step, crates/engine/src/cmd/caret.rs:219, computes horizontal movement through the current visible logical edge.
  - Uses: logical_edge, step_from_edge.
  - Used by: visual_lr, word_left, word_right, left, right.
- left, crates/engine/src/cmd/caret.rs:223, exposes immutable logical backward movement to Helix.
  - Uses: logical_step.
  - Used by: Helix movement and selection helpers.
- right, crates/engine/src/cmd/caret.rs:227, exposes logical forward movement to Helix.
  - Uses: logical_step.
  - Used by: Helix movement and selection helpers.

## Merge constraint

- Keep upstream's hidden-deletion and equation-entry guards while exposing left and right through logical_step for Helix.
- Native startup, apps/wordcraft/src/main.rs:525, retains custom's disabled startup update check after upstream startup restructuring.
- Existing equation and Helix movement regressions cover both sides of this integration.

## Helix input

- State, crates/ui-egui/src/keys/helix.rs:61, stores modal state, consumed text, the native keymap cache and active shortcut captures per canvas.
  - Uses: Mode, Pending, VecDeque, Keymap, Chord.
  - Used by: CanvasState, event, filter_events, claim_shortcuts, raw_events.
- set_mode, crates/ui-egui/src/keys/helix.rs:156, preserves the insertion position when leaving Insert and selects the current character.
  - Uses: select.helixCursor, caret.set, interrupt_ime, begin_insert.
  - Used by: Helix mode commands, Escape, custom mode bindings, repeat_insert.
- accepts_input, crates/ui-egui/src/keys/helix.rs:567, accepts the focused document canvas inside its native window scope while blocking popups and modals.
  - Uses: overlay::top, overlay::entry, CanvasState::focused.
  - Used by: filter_raw_events, raw_events, claim_shortcuts.
- owns_shortcut, crates/ui-egui/src/keys/helix.rs:577, identifies modal shortcut bindings and keeps plain printable keys on the committed-text path.
  - Uses: config::event_key, Config::binding, State.custom_prefix.
  - Used by: claim_shortcuts.
- claim_shortcuts, crates/ui-egui/src/keys/helix.rs:601, caches native shortcut candidates and captures conflicts while the document canvas has focus.
  - Uses: commands::keymap, Keymap::bindings, owns_shortcut, keys::capture.
  - Used by: WordApp::window_ui after control_ui.
- window_ui, crates/ui-egui/src/app.rs:448, filters document input and renews modal shortcut captures after painting and automation requests.
  - Uses: raw_events, claim_shortcuts, paint_window, show_overlays, control_ui.
  - Used by: WordApp::ui, WordApp::draw_entry.
- filter_events, crates/ui-egui/src/keys/helix.rs:630, filters modal events and records consumed text to suppress its routed editor copy.
  - Uses: event, after_event, State.filtered_text.
  - Used by: filter_raw_events, raw_events, keyboard regression tests.
- raw_events, crates/ui-egui/src/keys/helix.rs:677, applies captured modal shortcuts, forwards native fallbacks after mode changes, then filters remaining input.
  - Uses: accepts_input, keys::take_claimed, event, after_event, commands::fire, filter_events, State.filtered_text.
  - Used by: WordApp::window_ui.
- take_filtered_text, crates/ui-egui/src/keys/helix.rs:712, consumes a routed copy of text already handled by the fallback filter.
  - Uses: State.filtered_text.
  - Used by: page_input.
- page_input, crates/ui-egui/src/keys/canvas.rs:37, drops consumed Helix text before Insert-mode typing can see a command letter.
  - Uses: take_filtered_text, cancel, before_insert_input.
  - Used by: run_page_tool.
- normal_insert_select_and_escape_do_not_type_command_keys, crates/ui-egui/src/keys/helix/tests.rs:345, checks mode transitions at the insertion position and selection extension without command-letter insertion.
  - Uses: frame, text, event.
  - Used by: keyboard regression tests.
- dot_repeats_the_whole_insert_and_keeps_each_repetition_undoable, crates/ui-egui/src/keys/helix/tests.rs:613, checks insertion replay from the unchanged cursor and separate undo checkpoints.
  - Uses: frame, text, repeat_insert.
  - Used by: keyboard regression tests.
- input_method_commits_follow_modal_bindings_before_insert_mode, crates/ui-egui/src/keys/helix/tests.rs:658, checks committed IME bindings and the unchanged cursor when returning to Normal.
  - Uses: frame, event.
  - Used by: keyboard regression tests.
- full_runtime_insert_typing_escape_and_native_shortcuts_work, crates/ui-egui/src/keys/helix/tests.rs:804, checks typing and native shortcuts arriving together when entering Insert.
  - Uses: runtime_harness, runtime_batch, test_harness::frame.
  - Used by: keyboard regression tests.
- fallback_page_input_guard_prevents_normal_mode_mutations_without_raw_hook, crates/ui-egui/src/keys/helix/tests.rs:840, checks movement and committed-text ordering without the early hook.
  - Uses: runtime_harness, Harness::step.
  - Used by: keyboard regression tests.
- helix_shortcuts_take_priority_in_native_document_windows, crates/ui-egui/src/windows/tests.rs:1307, checks modal shortcut priority, custom prefixes, no_op, native fallback, Slash Find and Insert shortcuts.
  - Uses: Rig::new, Rig::windowless, Kit::send.
  - Used by: native window regression tests.
- helix_movements_and_insert_work_in_native_document_windows, crates/ui-egui/src/windows/tests.rs:1392, checks movement, arrows, Insert and Escape in child document windows.
  - Uses: Rig::new, Rig::windowless, Kit::send.
  - Used by: native window regression tests.
