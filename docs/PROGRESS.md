# PROGRESS

Format: one line per completed task, newest last, at most 20 words. Architecture and symbol details belong in docs/.

- Added native paragraph style spotlight blocks, matching Styles pane color indicators, persistent visibility and headless regression coverage.
- Merged Helix modal editing into custom, preserving Spotlight command dispatch and both branches' documentation.
- Helix mode-switch releases preserve paste tracking; copy/paste uses the system clipboard without private registers.
- Added Helix view alignment, mode-aware block caret, relative line numbers and optional active-line shading.
- Resolved documentation conflicts in the Helix follow-up merge into custom.
- Moved Spotlight paragraph badges outside the page and reserved canvas space for them.
- Resolved the main-to-custom merge, preserving Helix and Spotlight alongside upstream Backstage and paste fixes.
- Helix reuses Layout line numbering, and Insert routes shortcuts through WordCraft.
- Web Layout line numbers use a fixed compact gutter independent of print margins.
- Installer defaults to one build job to reduce memory pressure on machines with limited RAM.
- Installer defaults to two build jobs, balancing build speed and memory pressure.
- Added local Mardok article import with supported input formats, preserved edits, and imported validation context.
- Merged upstream main into custom, updating craft-libs patches, SplitArea revision, and keyboard tab filters.
- Fixed Helix o/O and append at paragraph breaks to stay on the current paragraph.
- Added vertical band culling for tile/background rendering and gated idle Helix/Spotlight canvas work.
- Merged Find and Replace formatting into custom, preserving Helix caret movement and upstream equation entry.
- Web Layout defers raster work and reuses Helix and Spotlight overlays while preserving native wheel distance.
- Fixed Web Layout canvas jitter on edits, styles, and scroll by skipping base rasters and keeping stand-in tiles.
- Mardok import and parse skip saving DesignCraft files when DesignCraft output is deselected.
- Replaced linked Mardok and DesignCraft dependencies with PATH subprocesses, preserving selected outputs, validation, bounded logs and AsciiDoc imports.
