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
