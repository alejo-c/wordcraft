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

- accepts_input, crates/ui-egui/src/keys/helix.rs:567, accepts the focused document canvas inside its native window scope while blocking popups and modals.
  - Uses: overlay::top, overlay::entry, CanvasState::focused.
  - Used by: filter_raw_events, raw_events.
- filter_events, crates/ui-egui/src/keys/helix.rs:578, filters modal events and records consumed text to suppress its routed editor copy.
  - Uses: event, after_event, State.filtered_text.
  - Used by: filter_raw_events, raw_events, keyboard regression tests.
- raw_events, crates/ui-egui/src/keys/helix.rs:625, handles native child-window input and clears text suppression when the early hook already ran.
  - Uses: accepts_input, filter_events, State.filtered_text.
  - Used by: WordApp::window_ui.
- take_filtered_text, crates/ui-egui/src/keys/helix.rs:639, consumes a routed copy of text already handled by the fallback filter.
  - Uses: State.filtered_text.
  - Used by: page_input.
- page_input, crates/ui-egui/src/keys/canvas.rs:37, drops consumed Helix text before Insert-mode typing can see a command letter.
  - Uses: take_filtered_text, cancel, before_insert_input.
  - Used by: run_page_tool.
- fallback_page_input_guard_prevents_normal_mode_mutations_without_raw_hook, crates/ui-egui/src/keys/helix/tests.rs:845, checks movement and committed-text ordering without the early hook.
  - Uses: runtime_harness, Harness::step.
  - Used by: keyboard regression tests.
- helix_movements_and_insert_work_in_native_document_windows, crates/ui-egui/src/windows/tests.rs:1307, checks movement, arrows, Insert and Escape in child document windows.
  - Uses: Rig::new, Rig::windowless, Kit::send.
  - Used by: native window regression tests.
