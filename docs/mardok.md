# Mardok integration

- Mardok is linked directly as native Rust libraries (`mardok-core`, `mardok-parser`, `mardok-validator` from `../../mardok/crates/*`) on non-wasm targets; WordCraft never spawns `cargo run` or an external Mardok CLI.
- `[profile.dev.package.core]` disables `debug-assertions` so Mardok's `core::config::detect_environment()` resolves to `Environment::Production` in both development and release builds of WordCraft.
- Production paths are used consistently: configuration and journal acronyms come from `~/.config/mardok/journals/*` (`mardok_core::config::get_journals_config_dir()`), templates/resources from `~/.local/share/mardok/`, and article outputs from `mardok_core::config::get_work_dir(journal, article_id)` (e.g. `~/documents/mardok/<journal>/<article_id>`).
- The journal selector in the Mardok ribbon is a `Select` control populated with the sorted journal directory acronyms discovered in `~/.config/mardok/journals/*` (cached briefly on `State` to avoid per-frame filesystem scans).
- The existing output directory override in Settings only controls validation discovery. Directory and JSON names must match the opened document stem.
- Parse requires a clean saved document. It reads the disk file directly through `mardok_parser::parse_from` without serializing or resaving through WordCraft.
- Supported outputs: JSON, HTML, SciELO XML, SciELO Markup, DesignCraft, PDF, IDML and EPUB.
- When multiple DesignCraft-backed outputs (`designcraft`, `pdf`, `idml`, `epub`) are selected together, `save_designcraft` runs once and the requested exports run in parallel alongside direct writers via `rayon::join`.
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
