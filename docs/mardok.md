# Mardok integration

Status: 2026-12-10. Native integration runs Mardok from PATH with versioned reports. Reinstallation and desktop acceptance remain pending.

- WordCraft uses std::process::Command to execute mardok from PATH. Arguments are passed separately, with input paths after --; no shell or cargo invocation is used.
- Mardok, its parser/validator and DesignCraft are absent from WordCraft's dependencies. The sibling Mardok checkout is needed only for developing the CLI contract.
- Run scripts/install in the Mardok repository before using this adapter. It installs the release CLI and matching configuration, templates and models. WordCraft reports missing executables and incompatible reports as failures.
- Mardok automation --protocol 1 --report PATH accepts info, parse, semantic, references and structure. Reports include protocol, success, complete, errors and warnings; execution failures include error.
- Mardok info returns its journals_dir and work_root using its own configuration code. Successful path discovery is cached; directory listing retains its existing refresh behavior. Installed release builds use production configuration and output paths.
- The journal selector in the Mardok ribbon is a `Select` control populated with the sorted journal directory acronyms discovered in `~/.config/mardok/journals/*` (cached briefly on `State` to avoid per-frame filesystem scans).
- The existing output directory override in Settings only controls validation discovery. Directory and JSON names must match the article input stem.
- Parse requires a clean saved document. Mardok reads the disk file directly without serializing or resaving through WordCraft.
- Import Article uses the host file picker for DOCX, ODT, JSON, IDML, DesignCraft and AsciiDoc files, then parses the selected disk file with the chosen journal and outputs. The open document and unsaved edits remain in place.
- SciELO Markup input is unsupported by the parser. HTML and SciELO XML remain output formats, not article input formats.
- Validation and output discovery follow the imported article until Parse Article selects the current document again. Standalone XML validation preserves this imported article context.
- Native automation calls mardok.import with path and optional wait=true; browser and confined automation retain the existing refusal.
- Supported outputs: JSON, HTML, SciELO XML, SciELO Markup, DesignCraft, PDF, IDML and EPUB.
- Mardok groups DesignCraft-backed outputs, builds the package once and exports in parallel with direct writers. Deselecting DesignCraft uses temporary packages and saves only selected outputs.
- Semantic validation loads article JSON and runs config and article validation inside Mardok. Typed counts distinguish findings from execution failures.
- References validation passes the article JSON directly. Mardok accepts its embedded references array or a standalone array; no extracted references file is required.
- Structure validation runs inside Mardok in parallel across matching XML files, including translations, and returns aggregate counts.
- Validate XML File selects an independent XML path for structure validation, without a journal or article JSON. The opened article and unsaved edits remain in place.
- Native automation uses `mardok.xml` with `path` and optional `wait=true`. The desktop user command opens the existing host file-picker service when `path` is omitted.
- Actions run on a background worker. Separate readers drain stdout and stderr into a shared private temporary log, retaining bounded output without pipe deadlocks. A child failure cannot crash WordCraft.
- Logs retain the existing output cap and display tail; truncation produces an incomplete outcome. Machine reports use a separate bounded temporary file that is removed after decoding. Only compact counts remain in State.report. Previous logs are deleted on replacement and session drop.
- The bottom panel is a single resizable Logs view that reads from the temporary log file on demand when open and closes via an `X` icon button (`wordcraft.close`, accessible name `Close Mardok Panel`).
- Native unconfined CLI/control automation uses the same registered commands as the ribbon. `wait=true` runs an action to completion; otherwise poll `mardok.status` (which also reports discovered `journals` and `log_file`).
- Mardok reads and writes its own directories outside WordCraft's automation roots, so actions, results and path discovery remain refused under confinement. Browser builds cannot spawn Mardok.
- Native filesystem and subprocess calls live under crates/engine/src/io/mardok.rs. Native integration tests remain native-only; browser command refusal is preserved.
- UI patterns: ribbon groups, `Select` for journals, standard checkboxes, nonmodal bottom region, selectable report text. Closing the panel returns focus to the document.
- Validation completion posts status and a polite live-region announcement. Keyboard tests cover journal selection, All outputs toggle, and closing the report panel.

## Verification commands

- Reusable native workflow: ~/code/scripts/wordcraft-mardok-verify.sh WORDCRAFT_DIR MARDOK_DIR. It retains logs and a staged development CLI under /tmp, runs targeted native/browser checks, and never installs the CLI or starts the app.

- `cargo check -p wordcraft-engine -p wordcraft-ui-egui`
- `cargo clippy -p wordcraft-engine -p wordcraft-ui-egui --all-targets --features craft/screen-testing -- -D warnings`
- `cargo test -p wordcraft-engine -p wordcraft-ui-egui --features craft/screen-testing mardok`
- `cargo test -p wordcraft-engine commands_do_not_touch_the_file_system_themselves`
- `cargo xtask layers`
- `cargo xtask wasm`

## Symbol locations

- Current adapter, task, report and regression locations are indexed in docs/map/mardok.md.

## Revision history

- 2026-11-30: Added local article import for every implemented Mardok input format and retained its validation context.
- 2026-12-04: Avoided saving DesignCraft files in the output directory when exporting PDF, IDML or EPUB with DesignCraft deselected.
- 2026-12-10: Replaced library dependencies with PATH subprocesses and versioned reports; retained output selection, validation context and logs, and exposed AsciiDoc input.

## Earlier verification results before subprocess migration

- Targeted Mardok engine and UI tests passed, including import format dispatch, preserved edits, validation context and keyboard cancellation.
- Workspace formatting and Clippy passed. Existing manifest and unused patch warnings remain.
- Native engine/UI checks, WebAssembly checks and layering checks passed after storage was restored.
- The headless ribbon screenshot was inspected; Import Article is visible in the Article group.
- Full CI stopped in its test build because the disk was full. Targeted verification completed after storage was restored.
- Desktop acceptance remains pending.

## Subprocess verification

- Engine and UI checks passed. Workspace formatting and strict Clippy passed; existing manifest and unused-patch warnings remain.
- Native Mardok regressions passed with the updated executable on PATH, including production path discovery, XML reports, imported context, explicit output arguments, confinement, log cleanup and bounded pipe draining.
- The filesystem-gateway regression, crate layering and WebAssembly library/test-target checks passed. Existing unrelated browser test warnings remain.
- Mardok CLI/validator unit tests and executable integration tests passed with LLVM. Executable export coverage produced selected JSON, IDML and EPUB files without unselected DesignCraft or PDF files.
- CLI-only strict Mardok Clippy passed. Broader Mardok Clippy remains blocked by existing validator and dependency violations; see its docs/cli.md.
- Full WordCraft CI passed formatting and Clippy, then sandbox restrictions denied control-test sockets. Targeted control and speech tests passed outside the sandbox. Logs: /tmp/wordcraft-mardok-ci-final.log, /tmp/wordcraft-mardok-control-tests.log and /tmp/wordcraft-mardok-speech-tests.log.
- The full engine suite reproduced the proofing and continuous-view navigation failures already tracked in TODO.md; its Mardok regressions passed. Log: /tmp/wordcraft-mardok-engine-tests.log.
- Reinstall using scripts/install in the Mardok repository, rebuild WordCraft and verify the native import, export, validation and Logs workflow.
