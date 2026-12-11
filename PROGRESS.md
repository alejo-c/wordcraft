# PROGRESS

Format: one line per completed task, newest last, at most twenty words.
- Find and Replace gained decoration criteria, replacement formatting, accessible controls, and regression coverage.
- Merged Find and Replace formatting into custom, preserving Helix caret movement and upstream equation entry.
- Web Layout defers raster work and reuses Helix and Spotlight overlays while preserving native wheel distance.
- Fixed Web Layout canvas jitter on edits, styles, and scroll by skipping base rasters and keeping stand-in tiles.
- Merged upstream main and Navigation search Enter/Escape handling into custom.
- Mardok import and parse skip saving DesignCraft files when DesignCraft output is deselected.
- Merged upstream main into custom, preserving Helix navigation, Mardok dependencies, startup preferences, and custom rendering patches.
- Restored Helix navigation in native document windows and prevented command letters leaking into Insert mode.
- Fixed Helix shortcut priority in Normal and Select while preserving native fallback and Insert shortcuts.
- Helix mode changes keep the insertion position instead of stepping to the previous character.
- Replaced linked Mardok and DesignCraft dependencies with PATH subprocesses, preserving selected outputs, validation, bounded logs and AsciiDoc imports.
- Added Mardok AsciiDoc export and DOCX/AsciiDoc conversion with native commands, filtered pickers and generated-path reporting.
