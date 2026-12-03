# WordCraft TODO

## Pending

- Verify Web Layout scrolling responsiveness and canvas stability after rebuilding, with Helix, Spotlight, and relative line numbers enabled.
  - Compare native mouse-wheel behavior with main, check typing and paragraph style changes for zero jitter, and check browser interaction.
  - Automated deferred-rendering, stand-in origin stability, wheel-distance, and overlay-cache regressions passed.

- Verify Find and Replace formatting in the native application and browser build.
  - Source: operator UI verification instructions; docs/find-replace-formatting.md.
  - Check keyboard navigation, screen-reader behavior, high contrast, enlarged text, and comparison with Word.

## Deferred / low priority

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
