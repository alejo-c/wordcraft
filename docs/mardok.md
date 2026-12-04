# Mardok integration

Status: 2026-11-30. Import Article selects any input supported by the linked Mardok parser; desktop acceptance remains pending.

- Mardok is linked directly as native Rust libraries (`mardok-core`, `mardok-parser`, `mardok-validator` from `../../mardok/crates/*`) on non-wasm targets; WordCraft never spawns `cargo run` or an external Mardok CLI.
- `[profile.dev.package.core]` disables `debug-assertions` so Mardok's `core::config::detect_environment()` resolves to `Environment::Production` in both development and release builds of WordCraft.
- Production paths are used consistently: configuration and journal acronyms come from `~/.config/mardok/journals/*` (`mardok_core::config::get_journals_config_dir()`), templates/resources from `~/.local/share/mardok/`, and article outputs from `mardok_core::config::get_work_dir(journal, article_id)` (e.g. `~/documents/mardok/<journal>/<article_id>`).
- The journal selector in the Mardok ribbon is a `Select` control populated with the sorted journal directory acronyms discovered in `~/.config/mardok/journals/*` (cached briefly on `State` to avoid per-frame filesystem scans).
- The existing output directory override in Settings only controls validation discovery. Directory and JSON names must match the article input stem.
- Parse requires a clean saved document. It reads the disk file directly through `mardok_parser::parse_from` without serializing or resaving through WordCraft.
- Import Article uses the host file picker for DOCX, ODT, JSON, IDML and DesignCraft files, then parses the selected disk file with the chosen journal and outputs. The open document and unsaved edits remain in place.
- SciELO Markup input is not offered because the linked parser reports it as unsupported. HTML and SciELO XML remain output formats, not article input formats.
- Validation and output discovery follow the imported article until Parse Article selects the current document again. Standalone XML validation preserves this imported article context.
- Native automation calls mardok.import with path and optional wait=true; browser and confined automation retain the existing refusal.
- Supported outputs: JSON, HTML, SciELO XML, SciELO Markup, DesignCraft, PDF, IDML and EPUB.
- When DesignCraft-backed outputs (`designcraft`, `pdf`, `idml`, `epub`) are selected, `export_formats` builds the DesignCraft package once and runs requested exports in parallel alongside direct writers via `rayon::join`. When `designcraft` is deselected, `pdf`/`idml`/`epub` use a temporary DesignCraft package that is deleted after export without writing `<id>.designcraft` to the output directory.
- Semantic validation loads article JSON through `mardok_parser::parse_from(..., InputFormat::JSON)` and runs `mardok_validator::Validator` in-process.
- References validation reads the `references` array from article JSON in memory and runs `mardok_validator::ReferenceValidator` directly without writing temporary files.
- Structure validation runs `mardok_validator::sps::validate::validate` in parallel across matching XML files (including translations).
- Validate XML File selects an independent XML path for structure validation, without a journal or article JSON. The opened article and unsaved edits remain in place.
- Native automation uses `mardok.xml` with `path` and optional `wait=true`. The desktop user command opens the existing host file-picker service when `path` is omitted.
- Library execution runs on a background worker thread (`wordcraft-mardok`) with panic catching (`catch_unwind`) and `mardok_core::progress::capture` so logs and errors never block or crash the UI.
- Action output is written to a private temporary log file (`wordcraft-mardok-log-*.log`) instead of being retained in session memory; only compact summary counts remain in `State.report`. The previous temporary log file is dropped and deleted as soon as a new action starts (and on session drop).
- The bottom panel is a single resizable Logs view that reads from the temporary log file on demand when open and closes via an `X` icon button (`wordcraft.close`, accessible name `Close Mardok Panel`).
- Native unconfined CLI/control automation uses the same registered commands as the ribbon. `wait=true` runs an action to completion; otherwise poll `mardok.status` (which also reports discovered `journals` and `log_file`).
- Mardok reads and writes its own user config/output directories outside WordCraft's automation read/write roots, so actions and results are refused under confinement. Browser builds cannot run native Mardok libraries.
- Native filesystem and Mardok library calls live under `crates/engine/src/io/mardok.rs` to preserve the filesystem-gateway invariant; the module is private to `engine::mardok`.
- UI patterns: ribbon groups, `Select` for journals, standard checkboxes, nonmodal bottom region, selectable report text. Closing the panel returns focus to the document.
- Validation completion posts status and a polite live-region announcement. Keyboard tests cover journal selection, All outputs toggle, and closing the report panel.

## Verification commands

- `cargo check -p wordcraft-engine -p wordcraft-ui-egui`
- `cargo clippy -p wordcraft-engine -p wordcraft-ui-egui --all-targets --features craft/screen-testing -- -D warnings`
- `cargo test -p wordcraft-engine -p wordcraft-ui-egui --features craft/screen-testing mardok`
- `cargo test -p wordcraft-engine commands_do_not_touch_the_file_system_themselves`
- `cargo xtask layers`
- `cargo xtask wasm`

## Import symbols

- INPUT_EXTENSIONS, crates/engine/src/mardok.rs:13. File extensions offered by the import picker. Used by WordApp::run.
- State::article_input, crates/engine/src/mardok.rs:47. Selects imported article or current document for validation and output discovery. Used by validation gates, status, prepare_task and results.
- input_format, crates/engine/src/mardok.rs:242. Detects implemented article inputs by extension. Used by import, parse_disabled and parse_input_format.
- import_disabled, crates/engine/src/mardok.rs:267. Gates import by native access, journal and output settings. Used by specs.
- import, crates/engine/src/mardok.rs:379. Executes mardok.import. Uses input_format and start; used by specs.
- parse_input_format, crates/engine/src/io/mardok.rs:142. Maps article extensions to native input formats. Used by prepare_task.
- prepare_task, crates/engine/src/io/mardok.rs:167. Builds import and validation tasks. Uses article_input and parse_input_format; used by process::start.
- process::start, crates/engine/src/io/mardok.rs:208. Retains imported input for subsequent validation; Parse Article returns to the current document.
- ribbon, crates/ui-egui/src/mardok.rs:26. Exposes Import Article using the registered command. Used by the ribbon dispatcher.
- results, crates/ui-egui/src/mardok.rs:151. Shows imported article output paths. Uses article_input; used by show.
- WordApp::run, crates/ui-egui/src/app/commands.rs:36. Opens the article picker when mardok.import has no path.
- AfterPick, crates/ui-egui/src/file_dialogs.rs:65. Tracks the article picker continuation with MardokImport. Used by WordApp::run and finish_pick.
- WordApp::finish_pick, crates/ui-egui/src/file_dialogs.rs:283. Dispatches the selected path or cancels without altering the document.
- importing_prepares_every_supported_input_without_an_open_document, crates/engine/src/mardok/tests.rs:207. Covers native format dispatch and import gates.
- imported_article_keeps_the_edited_document_and_targets_its_own_validation_outputs, crates/engine/src/mardok/tests.rs:237. Covers imported validation context, standalone XML and returning to document parsing.
- import_picker_opens_from_the_keyboard_and_cancellation_preserves_unsaved_work, crates/ui-egui/src/mardok.rs:232. Covers accessible keyboard activation and cancellation.

## Revision history

- 2026-11-30: Added local article import for every implemented Mardok input format and retained its validation context.
- 2026-12-04: Avoided saving DesignCraft files in the output directory when exporting PDF, IDML or EPUB with DesignCraft deselected.

## Verification results

- Targeted Mardok engine and UI tests passed, including import format dispatch, preserved edits, validation context and keyboard cancellation.
- Workspace formatting and Clippy passed. Existing manifest and unused patch warnings remain.
- Native engine/UI checks, WebAssembly checks and layering checks passed after storage was restored.
- The headless ribbon screenshot was inspected; Import Article is visible in the Article group.
- Full CI stopped in its test build because the disk was full. Targeted verification completed after storage was restored.
- Desktop acceptance remains pending.
