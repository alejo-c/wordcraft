# WordCraft TODO

## Pending

- Install the updated Mardok CLI with scripts/install in ../../mardok, then verify import, selected exports, validation and Logs in WordCraft.
  - Verify the AsciiDoc output checkbox and DOCX to AsciiDoc / AsciiDoc to DOCX pickers, including generated paths in Logs.
  - Compare conversion fidelity: the installed Mardok's synthetic round trip omitted the document title and rewrote heading/list representation.

- Verify Helix shortcut priority and caret mode changes in the native application and browser.
  - Check Normal/Select bindings, unbound native shortcuts, Insert shortcuts, and unchanged caret position when leaving Insert.

- Verify Web Layout scrolling responsiveness and canvas stability after rebuilding, with Helix, Spotlight, and relative line numbers enabled.
  - Compare native mouse-wheel behavior with main, check typing and paragraph style changes for zero jitter, and check browser interaction.
  - Automated deferred-rendering, stand-in origin stability, wheel-distance, and overlay-cache regressions passed.

- Verify Find and Replace formatting in the native application and browser build.
  - Source: operator UI verification instructions; docs/find-replace-formatting.md.
  - Check keyboard navigation, screen-reader behavior, high contrast, enlarged text, and comparison with Word.

## Deferred / low priority

- Investigate control-channel Helix text injection: ui.type with Slash returned success without opening Find in the headless preview.
  - Native raw Slash input passes its shortcut regression; the preview panel required engine.execute edit.find.
  - Logs: /tmp/wordcraft-helix-priority-review.log and /tmp/wordcraft-helix-priority-review-final.log.

- Diagnose the workspace test-build termination and rerun full CI.
  - Helix validation passed formatting and workspace Clippy, then cargo xtask ci terminated during test compilation with exit 143.
  - The cause is unknown. Log: /tmp/wordcraft-helix-ci-final.log.
  - Latest CI passed formatting and workspace Clippy, then failed during test compilation with missing output directories across workspace crates.
  - Latest log: /tmp/wordcraft-helix-priority-ci.log. Targeted checking, Clippy, Helix/native-window tests and layering passed after restarting Cargo without deleting caches.
  - Mardok migration CI passed formatting and workspace Clippy, then sandbox-denied sockets stopped control tests. Log: /tmp/wordcraft-mardok-ci-final.log.
  - Targeted control and speech socket tests passed outside the sandbox. Logs: /tmp/wordcraft-mardok-control-tests.log and /tmp/wordcraft-mardok-speech-tests.log.

- Investigate engine verification failures reproduced on upstream main at 3f33f90f.
  - cmd::packs::tests::swiss_german_and_portugal_portuguese_keep_their_languages_rules fails German hyphenation for Zusammenarbeit.
  - tests::page_down_and_up_move_by_a_page_in_the_continuous_views disagrees with Print Layout in Draft.
  - tests::page_down_and_up_never_stay_on_a_line_in_the_continuous_views stops moving backward in Draft.
  - Operator full CI log: /tmp/wordcraft-merge-ci.log; main baseline logs: /tmp/wordcraft-merge-main-page-tests.log and /tmp/wordcraft-merge-main-proofing-test.log.
  - Mardok migration engine verification reproduced these proofing and continuous-view failures; Mardok regressions passed. Log: /tmp/wordcraft-mardok-engine-tests.log.
  - AsciiDoc native CI reproduced the proofing and continuous-view failures; control tests and Mardok regressions passed. Log: /tmp/wordcraft-asciidoc-ci-native.log.

- Investigate session::layout::tests::layout_drops_stale_revision_slot_but_keeps_same_revision_mode under the full suite.
  - AsciiDoc native CI failed its same-revision alternate-mode cache assertion; the isolated test passed. The cause is unknown.
  - The layout source is unchanged by the AsciiDoc integration.
  - Logs: /tmp/wordcraft-asciidoc-ci-native.log and /tmp/wordcraft-asciidoc-layout-isolated.log.

- Investigate UI verification failures outside the scrolling change.
  - app::fonts::tests::interface_symbols_have_glyphs reports missing interface glyphs.
  - backstage::tests::about_stays_at_the_bottom_of_a_side_menu_that_fits assumes this branch has no community link.
  - The full UI suite crashed in libvulkan during a_level_line_dragged_by_its_middle_moves_and_stays_level.
  - Full CI stopped when sandbox restrictions denied control-test sockets; those tests passed outside the sandbox.

## DO-NOT list (load-bearing constraints)

- Preserve unrelated working-tree changes and existing test assertions.
- Keep document edits behind registered engine commands.

## Known commented-out code (do not re-enable without asking)

## Test commands

- cargo test --locked -p wordcraft-ui-egui --lib keys::helix
- cargo test --locked -p wordcraft-ui-egui --lib windows::tests::helix
- cargo check -p wordcraft-engine -p wordcraft-ui-egui
- cargo test -p wordcraft-engine
- cargo test -p wordcraft-ui-egui
- cargo xtask ci
- cargo xtask layers
- cargo xtask wasm

## External references

- https://github.com/storytold/wordcraft/pull/6746 — existing formatting search and replacement implementation.
