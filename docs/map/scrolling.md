# Scrolling and custom overlay performance

- show_pages, crates/ui-egui/src/canvas.rs:1046, skips PageView rasters in Web Layout and paints crisp background tiles with custom overlays.
  Uses: WordPages::skip_render, WebTileCache, paint_helix_overlays, spotlight::show.
  Used by: canvas::show.
- WebTileCache, crates/ui-egui/src/canvas/web_tiles.rs:83, retains bounded crisp Web Layout tiles, holds visible 1:1 stand-ins during rerenders, prefetches adjacent rows, and schedules rasters through the host JobQueue.
  Uses: WordPages, JobQueue, render_tile.
  Used by: canvas::show_pages.
- paint, crates/ui-egui/src/canvas/web_tiles.rs:194, uploads completed tiles, paints fresh or exact-size stand-in tiles, prefetches adjacent rows, and cancels jobs outside the active range.
  Uses: WebTileCache, WordPages, host jobs, PageBody.
  Used by: canvas::show_pages.
- WordPages, crates/ui-egui/src/canvas/source.rs:25, shares immutable document and layout snapshots with page and tile jobs and returns Blank when skip_render is set for Web Layout.
  Uses: page_render_options, page_shows, ThumbRender::Later, ThumbRender::Blank.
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
- web_layout_edits_styles_and_scroll_keep_painted_tile_origin_stable, crates/ui-egui/src/canvas/tests/markup.rs:510, guards that Web Layout skips PageView base rasters and keeps tile origins unchanged across text edits, paragraph style changes, and scrolling.
  Uses: ManualJobs, real app frames, painted textured mesh bounds.
  Used by: UI crate tests.
- web_layout_custom_features_preserve_wheel_distance_and_reuse_overlays, crates/ui-egui/src/canvas/tests/markup.rs:617, compares native wheel displacement with custom features enabled and disabled and guards overlay reuse.
  Uses: native wheel input, Helix, Spotlight, relative line numbers, accessibility tree.
  Used by: UI crate tests.

# Verification

- Workspace formatting check, Clippy with denied warnings on wordcraft-ui-egui all targets, dependency layering check, and WebAssembly build check passed.
- Canvas markup tests (26/26), Spotlight tests (7/7), Helix tests (49/49), and web_layout_fills_the_window_width passed, including origin-stability assertions across edits, paragraph style changes, and scrolling.
- Native interactive verification of typing, paragraph styling, and scrolling in Web Layout remains for the operator.
