.
├── AGENTS.md
├── ATTRIBUTION.md
├── CLAUDE.md
├── Cargo.lock
├── Cargo.toml
├── GLOSSARY.md
├── LICENSE-APACHE
├── LICENSE-MIT
├── NOTICE
├── PROGRESS.md
├── README.md
├── ROADMAP.md
├── SECURITY.md
├── TODO.md
├── apps
│   ├── wordcraft
│   │   ├── Cargo.toml
│   │   ├── build.rs
│   │   ├── src
│   │   └── tests
│   ├── wordcraft-cli
│   │   ├── Cargo.toml
│   │   ├── src
│   │   └── tests
│   └── wordcraft-web
│       ├── Cargo.toml
│       ├── Trunk.toml
│       ├── index.html
│       └── src
├── assets
│   ├── app-icon
│   │   ├── README.md
│   │   ├── hicolor
│   │   ├── nightly-provenance.json
│   │   ├── wordcraft-1024.png
│   │   ├── wordcraft-macos-512.png
│   │   ├── wordcraft-nightly-1024.png
│   │   ├── wordcraft-nightly.icns
│   │   ├── wordcraft-nightly.ico
│   │   ├── wordcraft-nightly.png
│   │   ├── wordcraft.icns
│   │   ├── wordcraft.ico
│   │   └── wordcraft.svg
│   └── fonts
│       ├── Inter-Medium.ttf
│       ├── Inter-Regular.ttf
│       ├── Inter-SemiBold.ttf
│       ├── JetBrainsMono-Regular.ttf
│       ├── OFL-Inter.txt
│       ├── OFL-JetBrainsMono.txt
│       ├── OFL-SourceSans3.txt
│       ├── OFL-SourceSerif4.txt
│       ├── SourceSans3-Bold.ttf
│       ├── SourceSans3-It.ttf
│       ├── SourceSans3-Regular.ttf
│       ├── SourceSans3-Semibold.ttf
│       ├── SourceSerif4-Bold.ttf
│       ├── SourceSerif4-BoldIt.ttf
│       ├── SourceSerif4-It.ttf
│       ├── SourceSerif4-Regular.ttf
│       └── SourceSerif4-Semibold.ttf
├── clippy.toml
├── contributors
│   ├── contributors.json
│   └── people.toml
├── corpus
│   └── docx
│       └── README.md
├── craft-i18n.rev
├── crates
│   ├── control-key
│   │   ├── Cargo.toml
│   │   └── src
│   ├── doc
│   │   ├── Cargo.toml
│   │   ├── src
│   │   └── tests
│   ├── docbin
│   │   ├── Cargo.toml
│   │   └── src
│   ├── docx
│   │   ├── Cargo.toml
│   │   ├── src
│   │   └── tests
│   ├── engine
│   │   ├── Cargo.toml
│   │   ├── examples
│   │   ├── src
│   │   └── tests
│   ├── fonts
│   │   ├── Cargo.toml
│   │   ├── build.rs
│   │   ├── src
│   │   └── tests
│   ├── formats
│   │   ├── Cargo.toml
│   │   └── src
│   ├── geom
│   │   ├── Cargo.toml
│   │   └── src
│   ├── layout
│   │   ├── Cargo.toml
│   │   └── src
│   ├── mcp
│   │   ├── Cargo.toml
│   │   ├── src
│   │   └── tests
│   ├── pdf
│   │   ├── Cargo.toml
│   │   └── src
│   ├── render
│   │   ├── Cargo.toml
│   │   └── src
│   ├── ui-egui
│   │   ├── Cargo.toml
│   │   ├── build.rs
│   │   ├── examples
│   │   ├── icons
│   │   ├── src
│   │   └── tests
│   ├── validate
│   │   ├── Cargo.toml
│   │   ├── corpus
│   │   ├── model
│   │   ├── observation-contracts.md
│   │   ├── observations
│   │   ├── src
│   │   └── tests
│   └── zotero
│       ├── Cargo.toml
│       └── src
├── docs
│   ├── PROGRESS.md
│   ├── TODO.md
│   ├── adr
│   │   └── 0001-hidden-root-window.md
│   ├── architecture.md
│   ├── brand
│   │   ├── LICENSE-brand.txt
│   │   ├── artcraft-logo-white.png
│   │   ├── artcraft-logo-white.svg
│   │   ├── artcraft-logo.png
│   │   ├── artcraft-logo.svg
│   │   ├── artcraft-mark-black.png
│   │   ├── artcraft-mark-black.svg
│   │   ├── artcraft-mark.png
│   │   └── artcraft-mark.svg
│   ├── contributors.md
│   ├── control-protocol.md
│   ├── egui-037-migration-plan.md
│   ├── feature-names.md
│   ├── file-format-parity.md
│   ├── find-replace-formatting.md
│   ├── gaps.md
│   ├── hardware-parity.md
│   ├── images
│   │   ├── backstage.png
│   │   ├── dark.png
│   │   ├── design.png
│   │   ├── hero.png
│   │   ├── layout.png
│   │   ├── references.png
│   │   └── review.png
│   ├── index.md
│   ├── layout-parity.md
│   ├── localization-bs.md
│   ├── localization-hu.md
│   ├── localization-parity.md
│   ├── localization-sl.md
│   ├── localization-sv.md
│   ├── localization-tr.md
│   ├── map
│   │   ├── caret.md
│   │   ├── find-replace.md
│   │   ├── index.md
│   │   ├── mardok.md
│   │   └── scrolling.md
│   ├── mardok.md
│   ├── mcp.md
│   ├── nightly-release-preparation.md
│   ├── odf-interpretation.md
│   ├── odt-element-audit.md
│   ├── parity-checklist.md
│   ├── plans
│   │   └── multi-window-close.md
│   ├── recovery.md
│   ├── releasing.md
│   ├── roadmap.md
│   ├── shared-pdf.md
│   ├── specs
│   │   └── multi-window-close.md
│   ├── spelling-dictionaries.md
│   ├── spelling-review.md
│   ├── spotlight.md
│   ├── structure.md
│   ├── target-app-parity.md
│   ├── testing.md
│   ├── typing-parity.md
│   ├── ui-parity.md
│   └── zotero.md
├── log
│   ├── delta17-probe.py
│   ├── fredfix-round17-ci-baseline.json
│   ├── fredfix-round18-census-gates.json
│   ├── fredfix-round18-census.json
│   ├── fredfix-round18-final-gate-commands.json
│   ├── fredfix-round18-final-gate-summary.json
│   ├── fredfix-round18-final-gates.py
│   ├── fredfix-round18-final-source-hashes.json
│   ├── fredfix-round18-final-tool-versions.json
│   ├── fredfix-round18-finalize-evidence.py
│   ├── fredfix-round18-probe-evidence.json
│   ├── fredfix-round18-probes.py
│   ├── fredfix-round18-r1-r2-gates.json
│   ├── fredfix-round18-r3-gates.json
│   ├── fredfix-round18-r45-complete-gates.json
│   ├── fredfix-round18-register-delta.json
│   ├── fredfix-round18-result.md
│   ├── fredfix-round18-reviewed-diff.json
│   └── fredfix-round6-baseline-failures.json
├── packaging
│   ├── env.sh
│   ├── freebsd
│   │   └── package.sh
│   ├── icons.sh
│   ├── install
│   ├── linux
│   │   ├── ai.storyteller.wordcraft.desktop
│   │   ├── ai.storyteller.wordcraft.metainfo.xml.in
│   │   ├── ai.storyteller.wordcraft.mime.xml
│   │   ├── flatpak
│   │   ├── flatpak-bundle.sh
│   │   ├── flatpak-oci.sh
│   │   ├── nfpm.yaml
│   │   ├── nightly-arch-tar-test.sh
│   │   ├── nightly-arch-tar.sh
│   │   ├── nightly-launcher.sh
│   │   ├── nightly-package-test.sh
│   │   ├── nightly-tar-launch-test.sh
│   │   ├── nightly-tar-launch.sh
│   │   ├── nightly.sh
│   │   ├── package.sh
│   │   └── postinst.sh
│   ├── macos
│   │   ├── Info.plist.in
│   │   ├── dmg
│   │   ├── entitlements.plist
│   │   ├── import-cert.sh
│   │   ├── nightly-lib.sh
│   │   ├── nightly-sign.sh
│   │   ├── nightly-verify.sh
│   │   ├── nightly.sh
│   │   ├── nightly_plist.py
│   │   ├── nightly_plist_tests.py
│   │   ├── nightly_sign_tests.py
│   │   └── package.sh
│   ├── nightly-archive-tests.py
│   ├── nightly-archive.py
│   ├── nightly-common.sh
│   ├── nightly-icons-tests.py
│   ├── nightly-icons.py
│   ├── nightly-release-tests.py
│   ├── nightly-tests.py
│   ├── nightly_paths.py
│   ├── web
│   │   ├── README.md
│   │   ├── _headers
│   │   └── package.sh
│   └── windows
│       ├── INSTALLATION.md
│       ├── README.md
│       ├── check-install-policy.ps1
│       ├── install-policy.json
│       ├── install-policy.wxi
│       ├── nightly-package-tests.ps1
│       ├── nightly-signing-tests.ps1
│       ├── nightly.ps1
│       ├── package.ps1
│       ├── sign.ps1
│       ├── test-install-policy.ps1
│       ├── test-packaging-script.ps1
│       └── wordcraft.wxs
├── rustfmt.toml
├── sonar-project.properties
└── xtask
    ├── Cargo.toml
    └── src
        ├── assets.rs
        ├── docx_corpus.rs
        ├── ico.rs
        ├── layers.rs
        ├── main.rs
        ├── parity.rs
        ├── stats.rs
        ├── version.rs
        └── visual_diff.rs
