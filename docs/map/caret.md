# Caret movement

- lr, crates/engine/src/cmd/caret.rs:112, collapses selections, handles visual movement, and enters adjacent equations before moving horizontally.
  - Uses: extend, bidi_para, visual_lr, into_equation, mv, left, right.
  - Used by: caret.left and caret.right command specifications.
- into_equation, crates/engine/src/cmd/caret.rs:137, opens the equation beside the caret at the appropriate end.
  - Uses: document object lookup, equation::edit_at, MathPos.
  - Used by: lr when not extending or leaving an equation.
- left, crates/engine/src/cmd/caret.rs:180, computes the preceding caret position without requiring a mutable session.
  - Uses: paragraph boundaries and the preceding paragraph.
  - Used by: lr through a mutable-session adapter, visual_lr, and Helix movement.

## Merge constraint

- Keep the equation-entry guard from upstream and the mutable-session adapter around custom's immutable left helper.
- Existing equation and Helix movement regressions cover both sides of this integration.
