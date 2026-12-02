//! Crisp 1:1 device-pixel tile cache for Web Layout.
//!
//! Web Layout lays the whole document out as one continuous tall page. `PageView`'s built-in
//! renderer caps a page's base texture to `texture_side` (blurring tall pages) and holds/drops its
//! single detail texture while scrolling.

use std::collections::HashMap;
use std::sync::Arc;

use craft::host::queue::{JobQueue, Priority, QueueOptions};
use craft::host::{Jobs, Wake};
use craft::pages::ui::{PageBody, PlacedPage};
use egui::{Color32, Rect, TextureHandle, TextureId, TextureOptions, Ui, pos2};

use super::source::WordPages;

const TILE_H_PX: u32 = 512;

/// Horizontal tile width in device pixels when the page itself exceeds the GPU texture limit.
const WIDE_TILE_W_PX: u32 = 1024;

/// Maximum GPU memory kept for cached Web Layout tiles (64 MiB).
const MAX_CACHE_BYTES: usize = 64 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct TileKey {
    page: usize,
    rev: u64,
    scale_key: u64,
    tile_w: u32,
    tile_h: u32,
    col: u32,
    row: u32,
}

struct TileEntry {
    texture: TextureHandle,
    bytes: usize,
    last_used: u64,
}

/// LRU-bounded GPU tile cache for Web Layout pages.
#[derive(Default)]
pub(crate) struct WebTileCache {
    tiles: HashMap<TileKey, TileEntry>,
    pending: HashMap<TileKey, u64>,
    jobs: Option<JobQueue<TileKey, wordcraft_render::Rendered>>,
    tick: u64,
    total_bytes: usize,
    /// Number of crisp tiles painted during the most recent pass.
    pub(crate) last_painted: usize,
}

impl WebTileCache {
    /// Drops every cached tile and frees its GPU texture.
    pub(crate) fn clear(&mut self) {
        self.tiles.clear();
        self.pending.clear();
        self.jobs = None;
        self.total_bytes = 0;
        self.last_painted = 0;
    }

    /// Number of resident tile textures.
    pub(crate) fn len(&self) -> usize {
        self.tiles.len()
    }

    /// Total uncompressed RGBA bytes of resident tiles.
    #[cfg(test)]
    pub(crate) fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    /// Drops tiles for `page` from an older content/view revision or zoom scale.
    fn prune_stale(&mut self, page: usize, rev: u64, scale_key: u64) {
        let mut freed = 0usize;
        self.tiles.retain(|k, entry| {
            let keep = k.page != page || (k.rev == rev && k.scale_key == scale_key);
            if !keep {
                freed += entry.bytes;
            }
            keep
        });
        self.total_bytes = self.total_bytes.saturating_sub(freed);
    }

    fn get_or_render(&mut self, key: TileKey, tick: u64, build: impl FnOnce() -> wordcraft_render::Rendered + Send + 'static) -> Option<TextureId> {
        if let Some(entry) = self.tiles.get_mut(&key) {
            entry.last_used = tick;
            return Some(entry.texture.id());
        }
        if let Some(used) = self.pending.get_mut(&key) {
            *used = tick;
        } else if let Some(jobs) = &self.jobs {
            self.pending.insert(key, tick);
            jobs.submit(key, Priority::VISIBLE, move |_| build());
        }
        None
    }

    fn receive(&mut self, ctx: &egui::Context) {
        let Some(jobs) = &self.jobs else { return };
        while let Some(done) = jobs.try_recv() {
            let Some(last_used) = self.pending.remove(&done.key) else { continue };
            let img = done.result;
            let bytes = img.pixels.len();
            let color_image = egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels);
            let texture = ctx.load_texture(format!("web_tile_{:?}", done.key), color_image, TextureOptions::NEAREST);
            if let Some(old) = self.tiles.insert(done.key, TileEntry { texture, bytes, last_used }) {
                self.total_bytes = self.total_bytes.saturating_sub(old.bytes);
            }
            self.total_bytes = self.total_bytes.saturating_add(bytes);
        }
    }

    /// Evicts least-recently-used tiles from earlier frames until within [`MAX_CACHE_BYTES`].
    fn evict(&mut self, current_tick: u64) {
        while self.total_bytes > MAX_CACHE_BYTES {
            let oldest =
                self.tiles.iter().filter(|(_, entry)| entry.last_used < current_tick).min_by_key(|(_, entry)| entry.last_used).map(|(k, _)| *k);
            let Some(key) = oldest else { break };
            if let Some(entry) = self.tiles.remove(&key) {
                self.total_bytes = self.total_bytes.saturating_sub(entry.bytes);
            }
        }
    }
}

#[derive(Clone, Copy)]
struct TilePass {
    clip_base: Rect,
    ppp: f32,
    max_tex: u32,
    tick: u64,
}

/// Paints crisp 1:1 device-pixel tiles for every visible Web Layout page in `body`.
pub(super) fn paint(cache: &mut WebTileCache, ui: &Ui, source: &WordPages, body: &PageBody<'_>, host_jobs: &Arc<dyn Jobs>) {
    if body.pass.is_none() {
        return;
    }
    let ctx = ui.ctx();
    if cache.jobs.is_none() {
        let wake = ctx.clone();
        cache.jobs = Some(JobQueue::new(
            Arc::clone(host_jobs),
            Wake::new(move || wake.request_repaint()),
            QueueOptions { lanes: usize::from(!cfg!(target_arch = "wasm32")), name: "wordcraft-web-tiles", ..QueueOptions::default() },
        ));
    }
    #[cfg(target_arch = "wasm32")]
    if let Some(jobs) = &cache.jobs {
        jobs.run_inline(1);
    }
    cache.receive(ctx);
    let ppp = ctx.pixels_per_point();
    if !ppp.is_finite() || ppp <= 0.0 {
        return;
    }
    let max_tex = craft::ui::primitives::textures::texture_side(ctx).clamp(1, wordcraft_render::MAX_SIDE);
    cache.tick = cache.tick.wrapping_add(1);
    let pass = TilePass { clip_base: body.rect.intersect(ui.clip_rect()), ppp, max_tex, tick: cache.tick };
    let mut painted = 0usize;

    for placed in body.pages {
        painted += paint_page(cache, ui, source, placed, pass);
    }
    cache.pending.retain(|_, used| *used == pass.tick);
    if let Some(jobs) = &cache.jobs {
        jobs.reprioritize(|key, priority| cache.pending.contains_key(key).then_some(priority));
    }
    #[cfg(target_arch = "wasm32")]
    if !cache.pending.is_empty() {
        ctx.request_repaint();
    }
    cache.evict(pass.tick);
    cache.last_painted = painted;
}

fn paint_page(cache: &mut WebTileCache, ui: &Ui, source: &WordPages, placed: &PlacedPage, pass: TilePass) -> usize {
    let TilePass { clip_base, ppp, max_tex, tick } = pass;
    if source.layout_ref().pages.get(placed.page).is_none() {
        return 0;
    }
    let (top, bottom) = placed.band;
    let band = Rect::from_min_max(pos2(placed.rect.min.x, placed.rect.min.y + top), pos2(placed.rect.max.x, placed.rect.min.y + bottom))
        .intersect(clip_base);
    if !band.is_positive() {
        return 0;
    }
    let ppp64 = f64::from(ppp);
    let scale_px = placed.scale * ppp64;
    if !scale_px.is_finite() || scale_px <= 0.0 {
        return 0;
    }

    let page_px_w = (f64::from(placed.rect.width()) * ppp64).round().clamp(1.0, f64::from(u32::MAX)) as u32;
    let page_px_h = (f64::from(placed.rect.height()) * ppp64).round().clamp(1.0, f64::from(u32::MAX)) as u32;
    let tile_w = if page_px_w <= max_tex { page_px_w } else { WIDE_TILE_W_PX.min(max_tex) };
    let tile_h = TILE_H_PX.min(max_tex);
    let origin_x_px = (f64::from(placed.rect.min.x) * ppp64).round();
    let origin_y_px = (f64::from(placed.rect.min.y) * ppp64).round();

    let vis_x0 = ((f64::from(band.min.x) * ppp64).floor() - origin_x_px).clamp(0.0, f64::from(page_px_w)) as u32;
    let vis_y0 = ((f64::from(band.min.y) * ppp64).floor() - origin_y_px).clamp(0.0, f64::from(page_px_h)) as u32;
    let vis_x1 = ((f64::from(band.max.x) * ppp64).ceil() - origin_x_px).clamp(0.0, f64::from(page_px_w)) as u32;
    let vis_y1 = ((f64::from(band.max.y) * ppp64).ceil() - origin_y_px).clamp(0.0, f64::from(page_px_h)) as u32;
    if vis_x0 >= vis_x1 || vis_y0 >= vis_y1 {
        return 0;
    }

    let rev = source.page_key(placed.page);
    let scale_key = (scale_px * 1024.0).round() as u64;
    cache.prune_stale(placed.page, rev, scale_key);

    let opts = source.render_options(placed.page);
    let painter = ui.painter().with_clip_rect(band);
    let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));

    let col_start = vis_x0 / tile_w;
    let col_end = vis_x1.saturating_sub(1) / tile_w;
    let row_start = vis_y0 / tile_h;
    let row_end = vis_y1.saturating_sub(1) / tile_h;
    let mut painted = 0usize;

    for row in row_start..=row_end {
        let y0 = row.saturating_mul(tile_h);
        let y1 = y0.saturating_add(tile_h).min(page_px_h);
        let h = y1.saturating_sub(y0);
        if h == 0 {
            continue;
        }
        for col in col_start..=col_end {
            let x0 = col.saturating_mul(tile_w);
            let x1 = x0.saturating_add(tile_w).min(page_px_w);
            let w = x1.saturating_sub(x0);
            if w == 0 {
                continue;
            }
            let key = TileKey { page: placed.page, rev, scale_key, tile_w, tile_h, col, row };
            let doc = source.doc();
            let layout = source.layout();
            let opts = opts.clone();
            let Some(tex_id) = cache
                .get_or_render(key, tick, move || wordcraft_render::render_tile(&doc, &layout.pages[key.page], (x0, y0), (w, h), scale_px, &opts))
            else {
                continue;
            };
            let screen_rect = Rect::from_min_max(
                pos2(((origin_x_px + f64::from(x0)) / ppp64) as f32, ((origin_y_px + f64::from(y0)) / ppp64) as f32),
                pos2(((origin_x_px + f64::from(x1)) / ppp64) as f32, ((origin_y_px + f64::from(y1)) / ppp64) as f32),
            );
            painter.image(tex_id, screen_rect, uv, Color32::WHITE);
            painted += 1;
        }
    }
    painted
}
