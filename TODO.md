# WordCraft TODO

## Pending

- Verify Web Layout scrolling responsiveness and canvas stability after rebuilding, with Helix, Spotlight, and relative line numbers enabled.
  - Compare native mouse-wheel behavior with main, check typing and paragraph style changes for zero jitter, and check browser interaction.
  - Automated deferred-rendering, stand-in origin stability, wheel-distance, and overlay-cache regressions passed.

- Verify Find and Replace formatting in the native application and browser build.
  - Source: operator UI verification instructions; docs/find-replace-formatting.md.
  - Check keyboard navigation, screen-reader behavior, high contrast, enlarged text, and comparison with Word.

## Deferred / low priority

- Diagnose the workspace test-build termination and rerun full CI.
  - Helix validation passed formatting and workspace Clippy, then cargo xtask ci terminated during test compilation with exit 143.
  - The cause is unknown. Log: /tmp/wordcraft-helix-ci-final.log.

- Make Mardok's native integration tests compatible with the upstream WebAssembly test-compilation gate without reducing native coverage.
  - xtask now checks engine test targets for wasm32-unknown-unknown; crates/engine/src/mardok/tests.rs imports native-only mardok_core, mardok_parser and process.
  - The WebAssembly library check passes; the added test-target check fails. Log: /tmp/wordcraft-merge-wasm.log.
  - Reproduced during Helix validation: libraries pass; engine tests still fail on native-only Mardok imports. Log: /tmp/wordcraft-helix-wasm.log.

- Investigate engine verification failures reproduced on upstream main at 3f33f90f.
  - cmd::packs::tests::swiss_german_and_portugal_portuguese_keep_their_languages_rules fails German hyphenation for Zusammenarbeit.
  - tests::page_down_and_up_move_by_a_page_in_the_continuous_views disagrees with Print Layout in Draft.
  - tests::page_down_and_up_never_stay_on_a_line_in_the_continuous_views stops moving backward in Draft.
  - Operator full CI log: /tmp/wordcraft-merge-ci.log; main baseline logs: /tmp/wordcraft-merge-main-page-tests.log and /tmp/wordcraft-merge-main-proofing-test.log.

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

- cargo check -p wordcraft-engine -p wordcraft-ui-egui
- cargo test -p wordcraft-engine
- cargo test -p wordcraft-ui-egui
- cargo xtask ci
- cargo xtask layers
- cargo xtask wasm

## External references

- https://github.com/storytold/wordcraft/pull/6746 — existing formatting search and replacement implementation.
