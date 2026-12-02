# WordCraft TODO

## Pending

- Verify Find and Replace formatting in the native application and browser build.
  - Source: operator UI verification instructions; docs/find-replace-formatting.md.
  - Check keyboard navigation, screen-reader behavior, high contrast, enlarged text, and comparison with Word.

## Deferred / low priority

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
