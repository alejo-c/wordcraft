use std::collections::BTreeMap;

use egui::{Align2, Color32, Rect, Sense, Ui, pos2, vec2};
use wordcraft_doc::{Document, Path, StoryRef};
use wordcraft_layout::{DocLayout, Page, Placed};

const BLOCK_WIDTH: f32 = 96.0;
const PAGE_GAP: f32 = 4.0;

pub(crate) fn gutter(app: &crate::WordApp) -> f32 {
    if app.ui.spotlight { BLOCK_WIDTH + PAGE_GAP } else { 0.0 }
}

pub(crate) fn on_left(app: &crate::WordApp) -> bool {
    app.session.view.styles_pane_dock != wordcraft_engine::StylesPaneDock::Left
}

pub(crate) fn right_gutter(app: &crate::WordApp) -> f32 {
    if app.ui.spotlight && !on_left(app) { gutter(app) } else { 0.0 }
}

pub(crate) fn is_default_paragraph_style(document: &Document, id: &str) -> bool {
    id == "Normal" || document.styles.get(id).is_some_and(|style| style.kind == wordcraft_doc::StyleKind::Paragraph && style.default)
}

#[derive(Debug)]
pub(crate) struct StyleBlock {
    style: String,
    name: String,
    top: f32,
    bottom: f32,
}

#[cfg(test)]
pub(crate) fn blocks(document: &Document, page: &Page) -> Vec<StyleBlock> {
    blocks_in_band(document, page, None)
}

fn blocks_in_band(document: &Document, page: &Page, band_y: Option<(f32, f32)>) -> Vec<StyleBlock> {
    let mut spans: BTreeMap<(StoryRef, Path), (f32, f32)> = BTreeMap::new();
    for item in &page.items {
        if let Placed::Lines { story, path, .. } = item {
            let (top, bottom) = item.vertical_span();
            if !top.is_finite() || !bottom.is_finite() || bottom <= top {
                continue;
            }
            if let Some((y0, y1)) = band_y
                && (bottom < y0 || top > y1)
            {
                continue;
            }
            spans
                .entry((*story, path.clone()))
                .and_modify(|span| {
                    span.0 = span.0.min(top);
                    span.1 = span.1.max(bottom);
                })
                .or_insert((top, bottom));
        }
    }
    spans
        .into_iter()
        .filter_map(|((story, path), (top, bottom))| {
            let paragraph = document.para(story, &path)?;
            let id = paragraph.props.style.as_deref().unwrap_or("Normal");
            if is_default_paragraph_style(document, id) {
                return None;
            }
            let name = document.styles.get(id).map(crate::i18n::style_name).unwrap_or_else(|| id.to_owned());
            Some(StyleBlock { style: id.to_owned(), name, top, bottom })
        })
        .collect()
}

pub fn color(id: &str) -> Color32 {
    let hash = id.bytes().fold(2166136261u32, |value, byte| (value ^ u32::from(byte)).wrapping_mul(16777619));
    Color32::from_rgb(70 + (hash % 140) as u8, 70 + ((hash >> 8) % 140) as u8, 70 + ((hash >> 16) % 140) as u8)
}

fn block_rect(page: &Page, rect: Rect, block: &StyleBlock, left: bool) -> Option<Rect> {
    let scale = rect.width() / page.w;
    if !scale.is_finite() || scale <= 0.0 {
        return None;
    }
    let x = if left { rect.left() - PAGE_GAP - BLOCK_WIDTH } else { rect.right() + PAGE_GAP };
    Some(Rect::from_min_max(pos2(x, rect.top() + block.top * scale), pos2(x + BLOCK_WIDTH, rect.top() + block.bottom * scale)))
}

fn paint_page(document: &Document, page: &Page, ui: &Ui, page_rect: Rect, clip: Rect, left: bool) {
    let scale = page_rect.width() / page.w;
    if !scale.is_finite() || scale <= 0.0 {
        return;
    }
    let band_y = (((clip.min.y - page_rect.min.y) / scale) - 64.0, ((clip.max.y - page_rect.min.y) / scale) + 64.0);
    for (index, block) in blocks_in_band(document, page, Some(band_y)).iter().enumerate() {
        let Some(rect) = block_rect(page, page_rect, block, left) else { continue };
        let visible = rect.intersect(clip);
        if !visible.is_positive() {
            continue;
        }
        let painter = ui.painter().with_clip_rect(visible);
        let fill = color(&block.style);
        painter.rect_filled(rect, 2.0, fill);
        let ink =
            if u32::from(fill.r()) * 299 + u32::from(fill.g()) * 587 + u32::from(fill.b()) * 114 > 145000 { Color32::BLACK } else { Color32::WHITE };
        painter.text(rect.left_center() + vec2(4.0, 0.0), Align2::LEFT_CENTER, &block.name, crate::theme::regular(10.0), ink);
        ui.interact(visible, ui.scope_id().with(("spotlight", page_rect.min.x.to_bits(), page_rect.min.y.to_bits(), index)), Sense::hover())
            .on_hover_text(&block.name);
    }
}

pub(crate) fn show(app: &crate::WordApp, ui: &Ui, layout: &DocLayout, rects: &[Rect], bands: &[(f64, f64)], viewport: Rect) {
    if !app.ui.spotlight {
        return;
    }
    let viewport = viewport.intersect(ui.clip_rect());
    if !viewport.is_positive() {
        return;
    }
    let left = on_left(app);
    let document = crate::canvas::page_doc(app);
    for (index, page) in layout.pages.iter().enumerate() {
        let Some(rect) = rects.get(index).copied() else { continue };
        let Some(&(top, bottom)) = bands.get(index) else { continue };
        let (top, bottom) = (top as f32, bottom as f32);
        let band = Rect::from_min_max(pos2(viewport.left(), rect.top() + top), pos2(viewport.right(), rect.top() + bottom));
        let clip = viewport.intersect(band);
        let edge = if left { rect.left() } else { rect.right() };
        let (min, max) = if left { (edge - gutter(app), edge) } else { (edge, edge + gutter(app)) };
        if clip.is_positive() && min < clip.right() && max > clip.left() {
            paint_page(document, page, ui, rect, clip, left);
        }
    }
}

#[cfg(test)]
mod tests;
