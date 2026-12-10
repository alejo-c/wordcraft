# WordCraft TODO

## Fix:

error[E0308]: mismatched types
   --> crates/ui-egui/src/canvas.rs:891:85
    |
891 |     cursor::paint_helix_cursorline(app, ui.painter(), layout, &rects, 1.0, focused, tokens);
    |     ------------------------------ arguments to this function are incorrect         ^^^^^^ expected `&Tokens`, found `Arc<UiTokens>`
    |
    = note: expected reference `&theme::legacy::Tokens`
                  found struct `std::sync::Arc<UiTokens>`
note: function defined here
   --> crates/ui-egui/src/canvas/cursor.rs:17:15
    |
 17 | pub(super) fn paint_helix_cursorline(
    |               ^^^^^^^^^^^^^^^^^^^^^^
...
 24 |     tokens: &crate::theme::Tokens,
    |     -----------------------------

error[E0308]: mismatched types
   --> crates/ui-egui/src/canvas.rs:892:53
    |
892 |     crate::spotlight::show(app, ui, layout, &rects, &out.layout.bands);
    |     ----------------------                          ^^^^^^^^^^^^^^^^^ expected `&[(f32, f32)]`, found `&Vec<(f64, f64)>`
    |     |
    |     arguments to this function are incorrect
    |
    = note: expected reference `&[(f32, f32)]`
               found reference `&std::vec::Vec<(f64, f64)>`
note: function defined here
   --> crates/ui-egui/src/spotlight.rs:97:15
    |
 97 | ...fn show(app: &crate::WordApp, ui: &Ui, layout: &DocLayout, rects: &[Rect], bands: &[(f32, f32)]) {
    |       ^^^^                                                                    --------------------

## Deferred / low priority

- After running scripts/install in ../../mardok, verify desktop Mardok imports including AsciiDoc, selected exports, cancellation, validation and Logs.
- Investigate the quality gate failures tracked in docs/roadmap.md, including Fit One Page, continuous-view navigation, ODT frame anchoring and language-pack rules.
- Investigate RTL template-caption alignment and U+3002 glyph coverage in backstage::tests::rtl_template_titles_are_right_aligned and theme::tests::interface_symbols_have_glyphs. See docs/spotlight.md.
- Align Spotlight tests and documentation with custom's disabled-by-default preference; two Spotlight regressions currently assume enabled.
- Resolve the existing full quality gate failures tracked in docs/roadmap.md.
- Resolve engine test failures in Swiss German/Portuguese language rules and moved ODT frame page anchoring.
- Investigate UI library failures in backstage::tests::rtl_template_titles_are_right_aligned and theme::tests::interface_symbols_have_glyphs.

## DO-NOT list (load-bearing constraints)

- Keep spotlight out of document formatting and exports; preserve native editing controls.
- Keep project context in docs/; do not create or read context/rust.md or docs/index.md.
- Keep Helix copy/paste on the user's system clipboard; do not add registers.
- Preserve native paste releases whose key press is consumed by the platform.

## Known commented-out code (do not re-enable without asking)

## Test commands

- cargo xtask ci
- cargo c -qp wordcraft-ui-egui
- cargo test -p wordcraft-ui-egui spotlight
- cargo test -p wordcraft-ui-egui keys::helix
- cargo test -p wordcraft-ui-egui --lib keys::
- cargo test -p wordcraft-engine helix

## External references
