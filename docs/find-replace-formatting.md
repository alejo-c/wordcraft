# Find and Replace formatting

- Source: operator request, with authorized reuse of https://github.com/storytold/wordcraft/pull/6746.
- The reused engine code was adapted to retain main's smart-quote replacement behavior.
- The shared craft-libs FindReplaceDialog remains the parent dialog. WordCraft adds a host checkbox that opens an app-specific formatting form.
- Open Search Options, then Show formatting options, to configure decorations.
- UI pattern: modeless Find and Replace parent, modal formatting options child, standard labelled select controls.
- Each decoration has independent search and replacement settings. Search Any ignores the property; Yes requires it; No excludes it. Replacement Unchanged leaves it alone; On and Off set it explicitly.
- Superscript and subscript cannot both be on. No Formatting clears both groups; OK keeps the choices; Cancel discards edits to the choices.
- For text searches, use Find Next, Replace, or Replace All in the parent. For empty Find what, use those actions in the formatting options dialog.
- Empty replacement text with replacement formatting preserves the found text. Empty replacement text without replacement formatting retains ordinary deletion behavior for a text query.
- A formatting-only search with neither replacement text nor replacement formatting is refused by the engine.
- Text matches must satisfy the criteria throughout; formatting inherited from character, paragraph, or table styles counts.
- Formatting-only matches are contiguous live text spans within individual paragraphs. Tracked deletions are excluded.
- Replacement formatting belongs to each command invocation. Search criteria persist until format is null or an empty object.
- Font, size, color, highlight, and style are available through the engine commands. Existing criteria survive opening the dialog and can be cleared with No Formatting.
- All edits run through registered engine commands and preserve undo, document protection, and tracked changes.
- Formatting choices, result counts, and errors are exposed in the accessibility tree; result messages use polite live regions.
- Native keyboard, screen-reader, high-contrast, enlarged-text, and Word comparison acceptance remain unverified.

## Commands

- edit.find, edit.advancedFind, edit.findNext, edit.findPrevious: format contains search criteria.
- edit.replace and edit.replaceAll: format contains search criteria; withFormat contains changes to apply.
- Boolean decoration keys: bold, italic, underline, strike, smallCaps, allCaps, hidden, subscript, superscript.
- Other keys: font, size, color, highlight, style. Replacement highlight takes a color name or false, rather than true for any color.

## Verification

- cargo check -p wordcraft-doc -p wordcraft-engine -p wordcraft-ui-egui
- cargo test -p wordcraft-engine find_formatting
- cargo test -p wordcraft-engine find_apostrophes
- cargo test -p wordcraft-ui-egui find_replace_formatting
- cargo test -p wordcraft-doc paths_between
- cargo xtask ci

## Local verification results

- Native cargo check passed for wordcraft-doc, wordcraft-engine, and wordcraft-ui-egui.
- Engine formatting regressions: passed, including intentional curly quotes with replacement formatting.
- UI formatting regressions: passed, including Search Options navigation, keyboard focus and selection, a polite result announcement, cancellation, reset, undo, and formatting-only actions.
- Final UI all-target Clippy check with warnings denied: passed.
- Built document test binary with paths_between filter: passed.
- Built engine test binary with replace filter: passed, including replacement formatting restrictions.
- Dependency-layer validation and the wasm32-unknown-unknown workspace check passed.
- Full cargo xtask ci passed fmt and Clippy, then stopped in existing application control-server tests because the sandbox denied local socket binding.
- The control-server tests passed when rerun outside the sandbox. The full CI run was not repeated; its later phases remained skipped.
- Existing Cargo manifest warnings about unused dependencies, workspace fields, and unused patches remain.
- Light and dark formatting-dialog screenshots and their accessibility trees were inspected headlessly. Native interaction and comparison with Word remain unverified.

## Integration with custom

- The feature branch is merged with custom's Helix, Spotlight, Mardok, and installer changes.
- Horizontal caret movement retains custom's immutable left helper through its mutable-session adapter and upstream's adjacent-equation entry guard.
- Existing custom plans and completed-work history remain in docs/TODO.md and docs/PROGRESS.md; the formatting acceptance queue remains in TODO.md.
- Native engine and UI checks passed after conflict resolution. Existing manifest and unused-patch warnings remain.
- Full CI passed formatting and workspace Clippy, then stopped with three engine failures: swiss_german_and_portugal_portuguese_keep_their_languages_rules, page_down_and_up_move_by_a_page_in_the_continuous_views, and page_down_and_up_never_stay_on_a_line_in_the_continuous_views.
- These failures concern the language-rule and continuous-view navigation areas already recorded in docs/spotlight.md and docs/ui-parity.md. Full CI was not repeated.
- The CI engine run passed the formatting search/replacement, Helix movement, and adjacent-equation entry regressions.
- Targeted Find and Replace formatting UI tests and the freshly built UI binary's Helix keyboard tests passed.
- Dependency-layer, asset-attribution, and WASM checks passed separately. Later full-CI phases were skipped after the engine failures.
