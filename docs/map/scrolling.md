# Scrolling and custom overlay performance

- show_pages, crates/ui-egui/src/canvas.rs:1046, combines main's deferred base page renderer with crisp tile jobs and custom overlays.
  Uses: WordPages::skip_detail, WebTileCache, paint_helix_overlays, spotlight::show.
  Used by: canvas::show.
- WebTileCache, crates/ui-egui/src/canvas/web_tiles.rs:44, retains bounded crisp Web Layout tiles and schedules missing rasters through the host JobQueue.
  Uses: WordPages, JobQueue, render_tile.
  Used by: canvas::show_pages.
- paint, crates/ui-egui/src/canvas/web_tiles.rs:139, uploads completed tiles, requests visible tiles, and cancels jobs outside the current viewport.
  Uses: WebTileCache, WordPages, host jobs, PageBody.
  Used by: canvas::show_pages.
- WordPages, crates/ui-egui/src/canvas/source.rs:25, shares immutable document and layout snapshots with page and tile jobs.
  Uses: page_render_options, page_shows, ThumbRender::Later.
  Used by: canvas::show_pages, canvas::show_reading, WebTileCache.
- LineNumberOverlay, crates/ui-egui/src/canvas/cursor.rs:7, retains the layout and transparent number raster over a padded vertical range.
  Uses: line_number_draws, page_render_options, render_items.
  Used by: paint_helix_line_numbers.
- Cache, crates/ui-egui/src/spotlight.rs:36, retains visible paragraph style spans across idle frames and scrolling within cached coverage.
  Uses: blocks_in_band, shown DocLayout identity.
  Used by: spotlight::show.
- web_layout_scrolling_defers_rasters_and_reuses_crisp_tiles, crates/ui-egui/src/canvas/tests/markup.rs:452, guards background rendering, tile reuse, layout reuse, memory bounds, and cache release.
  Uses: ManualJobs, real app frames.
  Used by: UI crate tests.
- web_layout_custom_features_preserve_wheel_distance_and_reuse_overlays, crates/ui-egui/src/canvas/tests/markup.rs:509, compares native wheel displacement with custom features enabled and disabled and guards overlay reuse.
  Uses: native wheel input, Helix, Spotlight, relative line numbers, accessibility tree.
  Used by: UI crate tests.

# Verification

- Native crate checking, scoped formatting, Clippy with denied warnings, dependency layering, and WebAssembly checking passed.
- Canvas markup regressions passed, including deferred rasterization, native wheel distance, cache reuse, and invalidation after edits.
- Helix and Spotlight test groups passed.
- Inspected light and dark headless Web Layout previews with all custom features enabled and read both accessibility trees.
- The settled tree exposes a Canvas named Document with document TextRun descendants.
- Full CI passed formatting and Clippy, then stopped because the sandbox denied control-test sockets. All control-server tests passed outside the sandbox.
- The full UI suite reported missing interface glyphs and an About-menu community-link assumption, then crashed during Vulkan initialization in an object screenshot test. These remain outside this change.
- Native responsiveness and browser interaction remain for operator verification.
