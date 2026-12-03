//! Crisp 1:1 device-pixel tile cache for Web Layout.
//!
//! Web Layout lays the whole document out as one continuous tall page. `PageView`'s built-in
//! renderer caps a page's base texture to `texture_side` (blurring tall pages) and holds/drops its
//! single detail texture while scrolling.

use std::collections::HashMap;
use std::ops::RangeInclusive;
use std::sync::Arc;

use craft::host::queue::{JobQueue, Priority, QueueOptions};
use craft::host::{Jobs, Wake};
use craft::pages::ui::{PageBody, PlacedPage};
use egui::{Color32, Rect, TextureHandle, TextureId, TextureOptions, Ui, pos2};

use super::source::WordPages;

const TILE_H_PX: u32 = 512;

const WIDE_TILE_W_PX: u32 = 1024;

const MAX_CACHE_BYTES: usize = 64 * 1024 * 1024;

const PREFETCH_ROWS: u32 = 1;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct TileSlot {
    page: usize,
    scale_key: u64,
    tile_w: u32,
    tile_h: u32,
    col: u32,
    row: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct TileKey {
    slot: TileSlot,
    rev: u64,
    w: u32,
    h: u32,
}

struct TileEntry {
    rev: u64,
    width: u32,
    height: u32,
    texture: TextureHandle,
    bytes: usize,
    last_used: u64,
}

struct PendingTile {
    last_used: u64,
    priority: Priority,
}

struct ReadyTile {
    id: TextureId,
    width: u32,
    height: u32,
    fresh: bool,
}

#[derive(Default)]
struct PaintedCounts {
    fresh: usize,
    #[cfg(test)]
    standin: usize,
}

struct PruneScope {
    page: usize,
    rev: u64,
    scale_key: u64,
    tile_w: u32,
    tile_h: u32,
    visible_cols: RangeInclusive<u32>,
    visible_rows: RangeInclusive<u32>,
}

#[derive(Default)]
pub(crate) struct WebTileCache {
    tiles: HashMap<TileSlot, TileEntry>,
    pending: HashMap<TileKey, PendingTile>,
    jobs: Option<JobQueue<TileKey, wordcraft_render::Rendered>>,
    tick: u64,
    total_bytes: usize,
    pub(crate) last_painted: usize,
    #[cfg(test)]
    pub(crate) last_standin_painted: usize,
}

impl WebTileCache {
    pub(crate) fn clear(&mut self) {
        self.tiles.clear();
        self.pending.clear();
        self.jobs = None;
        self.total_bytes = 0;
        self.last_painted = 0;
        #[cfg(test)]
        {
            self.last_standin_painted = 0;
        }
    }

    pub(crate) fn len(&self) -> usize {
        self.tiles.len()
    }

    #[cfg(test)]
    pub(crate) fn total_bytes(&self) -> usize {
        self.total_bytes
    }

    fn prune_stale(&mut self, scope: &PruneScope) {
        let mut freed = 0usize;
        self.tiles.retain(|slot, entry| {
            if slot.page != scope.page {
                return true;
            }
            let same_grid = slot.scale_key == scope.scale_key && slot.tile_w == scope.tile_w && slot.tile_h == scope.tile_h;
            let keep = same_grid && (entry.rev == scope.rev || (scope.visible_cols.contains(&slot.col) && scope.visible_rows.contains(&slot.row)));
            if !keep {
                freed += entry.bytes;
            }
            keep
        });
        self.total_bytes = self.total_bytes.saturating_sub(freed);
    }

    fn schedule(&mut self, key: TileKey, tick: u64, priority: Priority, build: impl FnOnce() -> wordcraft_render::Rendered + Send + 'static) {
        if let Some(pending) = self.pending.get_mut(&key) {
            pending.last_used = tick;
            if priority > pending.priority {
                pending.priority = priority;
            }
        } else if let Some(jobs) = &self.jobs {
            self.pending.insert(key, PendingTile { last_used: tick, priority });
            jobs.submit(key, priority, move |_| build());
        }
    }

    fn get_or_schedule(&mut self, key: TileKey, tick: u64, build: impl FnOnce() -> wordcraft_render::Rendered + Send + 'static) -> Option<ReadyTile> {
        if let Some(entry) = self.tiles.get_mut(&key.slot) {
            entry.last_used = tick;
            let fresh = entry.rev == key.rev && entry.width == key.w && entry.height == key.h;
            let ready = ReadyTile { id: entry.texture.id(), width: entry.width, height: entry.height, fresh };
            if !fresh {
                self.schedule(key, tick, Priority::VISIBLE, build);
            }
            return Some(ready);
        }
        self.schedule(key, tick, Priority::VISIBLE, build);
        None
    }

    fn receive(&mut self, ctx: &egui::Context) {
        let Some(jobs) = &self.jobs else { return };
        while let Some(done) = jobs.try_recv() {
            let Some(pending) = self.pending.remove(&done.key) else { continue };
            let img = done.result;
            let bytes = img.pixels.len();
            let color_image = egui::ColorImage::from_rgba_premultiplied([img.width as usize, img.height as usize], &img.pixels);
            let texture = ctx.load_texture(format!("web_tile_{:?}", done.key), color_image, TextureOptions::NEAREST);
            let entry = TileEntry { rev: done.key.rev, width: img.width, height: img.height, texture, bytes, last_used: pending.last_used };
            if let Some(old) = self.tiles.insert(done.key.slot, entry) {
                self.total_bytes = self.total_bytes.saturating_sub(old.bytes);
            }
            self.total_bytes = self.total_bytes.saturating_add(bytes);
        }
    }

    fn evict(&mut self, current_tick: u64) {
        while self.total_bytes > MAX_CACHE_BYTES {
            let oldest =
                self.tiles.iter().filter(|(_, entry)| entry.last_used < current_tick).min_by_key(|(_, entry)| entry.last_used).map(|(k, _)| *k);
            let Some(slot) = oldest else { break };
            if let Some(entry) = self.tiles.remove(&slot) {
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
            QueueOptions { lanes: QueueOptions::default_lanes().min(4), name: "wordcraft-web-tiles", ..QueueOptions::default() },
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
    let mut painted = PaintedCounts::default();

    for placed in body.pages {
        let counts = paint_page(cache, ui, source, placed, pass);
        painted.fresh += counts.fresh;
        #[cfg(test)]
        {
            painted.standin += counts.standin;
        }
    }
    cache.pending.retain(|_, pending| pending.last_used == pass.tick);
    if let Some(jobs) = &cache.jobs {
        jobs.reprioritize(|key, _| cache.pending.get(key).map(|pending| pending.priority));
    }
    #[cfg(target_arch = "wasm32")]
    if !cache.pending.is_empty() {
        ctx.request_repaint();
    }
    cache.evict(pass.tick);
    cache.last_painted = painted.fresh;
    #[cfg(test)]
    {
        cache.last_standin_painted = painted.standin;
    }
}

fn paint_page(cache: &mut WebTileCache, ui: &Ui, source: &WordPages, placed: &PlacedPage, pass: TilePass) -> PaintedCounts {
    let TilePass { clip_base, ppp, max_tex, tick } = pass;
    let Some(page) = source.layout_ref().pages.get(placed.page) else {
        return PaintedCounts::default();
    };
    let (top, bottom) = placed.band;
    let band = Rect::from_min_max(pos2(placed.rect.min.x, placed.rect.min.y + top), pos2(placed.rect.max.x, placed.rect.min.y + bottom))
        .intersect(clip_base);
    if !band.is_positive() {
        return PaintedCounts::default();
    }
    let ppp64 = f64::from(ppp);
    let scale_px = placed.scale * ppp64;
    if !scale_px.is_finite() || scale_px <= 0.0 {
        return PaintedCounts::default();
    }

    let page_px_w = (f64::from(page.w.max(0.0)) * scale_px).round().clamp(1.0, f64::from(u32::MAX)) as u32;
    let page_px_h = (f64::from(page.h.clamp(0.0, 1e6)) * scale_px).round().clamp(1.0, f64::from(u32::MAX)) as u32;
    let tile_w = if page_px_w <= max_tex { page_px_w } else { WIDE_TILE_W_PX.min(max_tex) };
    let tile_h = TILE_H_PX.min(max_tex);
    let origin_x_px = (f64::from(placed.rect.min.x) * ppp64).round();
    let origin_y_px = (f64::from(placed.rect.min.y) * ppp64).round();

    let vis_x0 = ((f64::from(band.min.x) * ppp64).floor() - origin_x_px).clamp(0.0, f64::from(page_px_w)) as u32;
    let vis_y0 = ((f64::from(band.min.y) * ppp64).floor() - origin_y_px).clamp(0.0, f64::from(page_px_h)) as u32;
    let vis_x1 = ((f64::from(band.max.x) * ppp64).ceil() - origin_x_px).clamp(0.0, f64::from(page_px_w)) as u32;
    let vis_y1 = ((f64::from(band.max.y) * ppp64).ceil() - origin_y_px).clamp(0.0, f64::from(page_px_h)) as u32;
    if vis_x0 >= vis_x1 || vis_y0 >= vis_y1 {
        return PaintedCounts::default();
    }

    let col_start = vis_x0 / tile_w;
    let col_end = vis_x1.saturating_sub(1) / tile_w;
    let row_start = vis_y0 / tile_h;
    let row_end = vis_y1.saturating_sub(1) / tile_h;

    let rev = source.page_key(placed.page);
    let scale_key = (scale_px * 1024.0).round() as u64;
    cache.prune_stale(&PruneScope {
        page: placed.page,
        rev,
        scale_key,
        tile_w,
        tile_h,
        visible_cols: col_start..=col_end,
        visible_rows: row_start..=row_end,
    });

    let opts = source.render_options(placed.page);
    let painter = ui.painter().with_clip_rect(band);
    let mut painted = PaintedCounts::default();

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
            let slot = TileSlot { page: placed.page, scale_key, tile_w, tile_h, col, row };
            let key = TileKey { slot, rev, w, h };
            let doc = source.doc();
            let layout = source.layout();
            let opts = opts.clone();
            let Some(tile) = cache.get_or_schedule(key, tick, move || {
                wordcraft_render::render_tile(&doc, &layout.pages[key.slot.page], (x0, y0), (w, h), scale_px, &opts)
            }) else {
                continue;
            };
            let draw_w = tile.width.min(w);
            let draw_h = tile.height.min(h);
            if draw_w == 0 || draw_h == 0 {
                continue;
            }
            let screen_rect = Rect::from_min_max(
                pos2(((origin_x_px + f64::from(x0)) / ppp64) as f32, ((origin_y_px + f64::from(y0)) / ppp64) as f32),
                pos2(
                    ((origin_x_px + f64::from(x0.saturating_add(draw_w))) / ppp64) as f32,
                    ((origin_y_px + f64::from(y0.saturating_add(draw_h))) / ppp64) as f32,
                ),
            );
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(draw_w as f32 / tile.width as f32, draw_h as f32 / tile.height as f32));
            painter.image(tile.id, screen_rect, uv, Color32::WHITE);
            if tile.fresh {
                painted.fresh += 1;
            } else {
                #[cfg(test)]
                {
                    painted.standin += 1;
                }
            }
        }
    }

    let max_row = page_px_h.saturating_sub(1) / tile_h;
    let prefetch_start = row_start.saturating_sub(PREFETCH_ROWS);
    let prefetch_end = row_end.saturating_add(PREFETCH_ROWS).min(max_row);
    for row in prefetch_start..=prefetch_end {
        if (row_start..=row_end).contains(&row) {
            continue;
        }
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
            let slot = TileSlot { page: placed.page, scale_key, tile_w, tile_h, col, row };
            if let Some(entry) = cache.tiles.get_mut(&slot)
                && entry.rev == rev
                && entry.width == w
                && entry.height == h
            {
                entry.last_used = tick;
                continue;
            }
            let key = TileKey { slot, rev, w, h };
            let doc = source.doc();
            let layout = source.layout();
            let opts = opts.clone();
            cache.schedule(key, tick, Priority::NEAR, move || {
                wordcraft_render::render_tile(&doc, &layout.pages[key.slot.page], (x0, y0), (w, h), scale_px, &opts)
            });
        }
    }
    painted
}
