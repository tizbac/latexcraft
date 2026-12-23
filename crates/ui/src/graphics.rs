//! Graphics inset previews: decoding, sizing and painting in the LyX style.
//!
//! LyX sizes graphics from the file's natural size, a percentage scale, explicit width/height
//! (including column/line percentages), rotation and clipping. The editor mirrors those
//! options live; formats that cannot be decoded (PDF/EPS/SVG in the browser) render a sized
//! placeholder frame instead of dropping the inset.

use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

use eframe::egui;
use egui::{
    Align2, Color32, FontId, Pos2, Rect, Stroke, StrokeKind, TextureHandle, TextureOptions, Ui,
    Vec2, pos2, vec2,
};
use latexcraft_core::GraphicsInset;

use crate::theme::Palette;

/// Reference text em used to express graphics dimensions in em-scaled placeholder spans.
pub const REFERENCE_EM_PT: f32 = 12.8;
/// Width of the text block on the reference page (820pt page minus margins) in em.
pub const PAGE_TEXT_WIDTH_EM: f32 = 740.0 / REFERENCE_EM_PT;

#[derive(Clone)]
pub struct ImageEntry {
    pub hash: u64,
    pub texture: Option<TextureHandle>,
    pub inverted: Option<TextureHandle>,
    pub dims: Option<(u32, u32)>,
}

fn dimensions() -> &'static Mutex<HashMap<String, (u32, u32)>> {
    static DIMS: OnceLock<Mutex<HashMap<String, (u32, u32)>>> = OnceLock::new();
    DIMS.get_or_init(|| Mutex::new(HashMap::new()))
}

pub fn clear_dimensions() {
    if let Ok(mut d) = dimensions().lock() {
        d.clear();
    }
}

pub fn register_dimensions(name: &str, width: u32, height: u32) {
    if let Ok(mut d) = dimensions().lock() {
        d.insert(name.to_string(), (width, height));
    }
}

pub fn image_dimensions(name: &str) -> Option<(u32, u32)> {
    dimensions().lock().ok().and_then(|d| d.get(name).copied())
}

pub fn hash_bytes(bytes: &[u8]) -> u64 {
    let mut h = 0xcbf29ce484222325u64;
    for b in bytes {
        h ^= *b as u64;
        h = h.wrapping_mul(0x100000001b3);
    }
    h
}

pub fn decode_image(bytes: &[u8]) -> Option<(u32, u32, egui::ColorImage)> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    if w == 0 || h == 0 || w > 8192 || h > 8192 {
        return None;
    }
    let color = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], img.as_raw());
    Some((w, h, color))
}

pub fn invert_color_image(color: &egui::ColorImage) -> egui::ColorImage {
    let pixels = color
        .pixels
        .iter()
        .map(|c| {
            Color32::from_rgba_unmultiplied(
                255u8.saturating_sub(c.r()),
                255u8.saturating_sub(c.g()),
                255u8.saturating_sub(c.b()),
                c.a(),
            )
        })
        .collect();
    egui::ColorImage {
        size: color.size,
        pixels,
        source_size: color.source_size,
    }
}

pub fn load_texture(ctx: &egui::Context, name: &str, color: egui::ColorImage) -> TextureHandle {
    ctx.load_texture(format!("graphics:{name}"), color, TextureOptions::LINEAR)
}

/// Intrinsic dimensions of a graphic as (width, height) in the reference em.
fn natural_em(g: &GraphicsInset) -> (f32, f32) {
    let file = g.filename().unwrap_or_default();
    match image_dimensions(&file) {
        Some((w, h)) if w > 0 && h > 0 => {
            // Raster images are assumed to be 96 dpi, like LyX's default display DPI.
            let w_pt = w as f32 * 72.0 / 96.0;
            let h_pt = h as f32 * 72.0 / 96.0;
            (w_pt / REFERENCE_EM_PT, h_pt / REFERENCE_EM_PT)
        }
        // PDF/EPS/SVG or not-yet-loaded images use a neutral card aspect ratio.
        _ => (24.0, 15.0),
    }
}

fn parse_lyx_length_em(raw: &str) -> Option<f32> {
    let t = raw.trim();
    if t.is_empty() {
        return None;
    }
    let parse_num = |s: &str| s.trim().parse::<f32>().ok().filter(|v| v.is_finite());
    for (suffix, scale) in [
        ("col%", PAGE_TEXT_WIDTH_EM / 100.0),
        ("text%", PAGE_TEXT_WIDTH_EM / 100.0),
        ("line%", PAGE_TEXT_WIDTH_EM / 100.0),
        ("%", PAGE_TEXT_WIDTH_EM / 100.0),
        ("baselineskip%", 1.2 / 100.0),
        ("em", 1.0),
        ("ex", 0.5),
        ("pt", 1.0 / REFERENCE_EM_PT),
        ("bp", 1.0 / REFERENCE_EM_PT),
        ("px", 0.75 / REFERENCE_EM_PT),
        ("pc", 12.0 / REFERENCE_EM_PT),
        ("in", 72.0 / REFERENCE_EM_PT),
        ("cm", 28.3464567 / REFERENCE_EM_PT),
        ("mm", 2.83464567 / REFERENCE_EM_PT),
    ] {
        if let Some(num) = t.strip_suffix(suffix)
            && let Some(v) = parse_num(num)
        {
            return Some(v * scale);
        }
    }
    // LyX treats a bare number as points.
    parse_num(t).map(|v| v / REFERENCE_EM_PT)
}

/// Displayed size in reference em, taking scale, width/height, keep-aspect and lyxscale into
/// account. Mirrors how LyX lays out its graphics preview.
pub fn display_size_em(g: &GraphicsInset) -> (f32, f32) {
    let (nat_w, nat_h) = natural_em(g);
    let ratio = (nat_w / nat_h.max(0.01)).max(0.01);
    let width = g.width().and_then(|v| parse_lyx_length_em(&v));
    let height = g.height().and_then(|v| parse_lyx_length_em(&v));
    let mut w;
    let mut h;
    match (width, height) {
        (Some(w0), Some(h0)) if w0 > 0.0 && h0 > 0.0 => {
            if g.keep_aspect_ratio() {
                let fit = (w0 / nat_w).min(h0 / nat_h);
                w = nat_w * fit;
                h = nat_h * fit;
            } else {
                w = w0;
                h = h0;
            }
        }
        (Some(w0), None) if w0 > 0.0 => {
            w = w0;
            h = w0 / ratio;
        }
        (None, Some(h0)) if h0 > 0.0 => {
            h = h0;
            w = h0 * ratio;
        }
        _ => {
            let s = g.scale_percent() / 100.0;
            w = nat_w * s;
            h = nat_h * s;
        }
    }
    if let Some(lyx) = g
        .option("lyxscale")
        .and_then(|v| v.trim().parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
    {
        let s = lyx / 100.0;
        w *= s;
        h *= s;
    }
    // Keep the editor usable: very large natural images are shown fitted to the page width.
    if w > PAGE_TEXT_WIDTH_EM && w > 0.0 {
        let s = PAGE_TEXT_WIDTH_EM / w;
        w *= s;
        h *= s;
    }
    if h > 64.0 && h > 0.0 {
        let s = 64.0 / h;
        w *= s;
        h *= s;
    }
    (w.max(1.0), h.max(1.2))
}

/// Placeholder text reserving the graphics' display area (one sentinel + transparent NBSPs).
pub fn placeholder(g: &GraphicsInset) -> String {
    let (w, _) = display_size_em(g);
    let n = ((w / 0.25).ceil() as usize).clamp(1, 2048);
    let mut s = String::with_capacity(3 + n * 2);
    s.push(crate::math_render::sentinel());
    for _ in 0..n {
        s.push('\u{00A0}');
    }
    s
}

pub fn rotation_origin_uv(origin: &str) -> Vec2 {
    match origin.trim() {
        "leftBottom" => vec2(0.0, 1.0),
        "rightBottom" => vec2(1.0, 1.0),
        "leftTop" => vec2(0.0, 0.0),
        "rightTop" => vec2(1.0, 0.0),
        "leftCenter" => vec2(0.0, 0.5),
        "rightCenter" => vec2(1.0, 0.5),
        "centerTop" => vec2(0.5, 0.0),
        "centerBottom" | "baseline" | "centerBaseline" => vec2(0.5, 1.0),
        _ => vec2(0.5, 0.5),
    }
}

pub fn rotate_origin_ui_label(origin: &str) -> &'static str {
    match origin.trim() {
        "leftBottom" => "Left bottom",
        "rightBottom" => "Right bottom",
        "leftTop" => "Left top",
        "rightTop" => "Right top",
        "leftCenter" => "Left center",
        "rightCenter" => "Right center",
        "centerTop" => "Top center",
        "centerBottom" => "Bottom center",
        "baseline" => "Baseline",
        "centerBaseline" => "Center baseline",
        _ => "Center",
    }
}

pub fn rotate_origins() -> &'static [(&'static str, &'static str)] {
    &[
        ("center", "Center"),
        ("leftBottom", "Left bottom"),
        ("rightBottom", "Right bottom"),
        ("leftTop", "Left top"),
        ("rightTop", "Right top"),
        ("leftCenter", "Left center"),
        ("rightCenter", "Right center"),
        ("centerTop", "Top center"),
        ("centerBottom", "Bottom center"),
        ("baseline", "Baseline"),
        ("centerBaseline", "Center baseline"),
    ]
}

fn shorten(s: &str, max_chars: usize) -> String {
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
    out.push('…');
    out
}

/// Paints a graphics inset inside `rect` (already sized to its displayed dimensions).
pub fn paint_graphic(
    ui: &Ui,
    painter: &egui::Painter,
    rect: Rect,
    g: &GraphicsInset,
    texture: Option<egui::TextureId>,
    palette: &Palette,
    selected: bool,
) {
    let filename = g.filename().unwrap_or_default();
    let draft = g.draft();
    if let Some(tex) = texture {
        let angle = g.rotate_angle();
        if angle.abs() > 0.0001 {
            let origin = rotation_origin_uv(&g.rotate_origin());
            let image = egui::Image::new((tex, rect.size()))
                .rotate(-angle.to_radians(), origin)
                .tint(if draft {
                    Color32::from_rgba_unmultiplied(255, 255, 255, 210)
                } else {
                    Color32::WHITE
                });
            image.paint_at(ui, rect);
        } else {
            let tint = if draft {
                Color32::from_rgba_unmultiplied(255, 255, 255, 210)
            } else {
                Color32::WHITE
            };
            painter.image(
                tex,
                rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                tint,
            );
        }
    } else {
        painter.rect_filled(rect, 3.0, palette.sunken);
        painter.rect_stroke(
            rect,
            3.0,
            Stroke::new(1.0, palette.border),
            StrokeKind::Inside,
        );
        // A small picture glyph in the upper-left corner of the placeholder frame.
        let glyph = Rect::from_min_size(rect.min + vec2(8.0, 8.0), vec2(22.0, 18.0));
        if rect.width() > 70.0 && rect.height() > 42.0 {
            painter.rect_stroke(
                glyph,
                2.0,
                Stroke::new(1.2, palette.muted),
                StrokeKind::Inside,
            );
            painter.line_segment(
                [
                    pos2(glyph.left() + 3.0, glyph.bottom() - 4.0),
                    pos2(glyph.left() + 9.0, glyph.center().y),
                ],
                Stroke::new(1.2, palette.muted),
            );
            painter.line_segment(
                [
                    pos2(glyph.left() + 9.0, glyph.center().y),
                    pos2(glyph.right() - 3.0, glyph.bottom() - 4.0),
                ],
                Stroke::new(1.2, palette.muted),
            );
            painter.circle_filled(
                pos2(glyph.right() - 6.0, glyph.top() + 5.0),
                2.0,
                palette.muted,
            );
        }
        let base = filename
            .rsplit(['/', '\\'])
            .next()
            .filter(|s| !s.is_empty())
            .unwrap_or(&filename);
        let compact = rect.height() < 34.0 || rect.width() < 110.0;
        if compact {
            painter.text(
                rect.center(),
                Align2::CENTER_CENTER,
                shorten(base, 22),
                FontId::proportional(10.0),
                palette.muted,
            );
        } else {
            let title_y = rect.center().y - 5.0;
            painter.text(
                pos2(rect.center().x, title_y),
                Align2::CENTER_CENTER,
                shorten(base, 36),
                FontId::proportional(11.0),
                palette.muted,
            );
            let detail = match image_dimensions(&filename) {
                Some((w, h)) => format!("{w} × {h} px · preview unavailable"),
                None => "graphics · preview unavailable".to_string(),
            };
            painter.text(
                pos2(rect.center().x, title_y + 15.0),
                Align2::CENTER_CENTER,
                shorten(&detail, 44),
                FontId::proportional(9.5),
                palette.faint,
            );
        }
    }
    if draft {
        let badge = Rect::from_min_size(rect.min + vec2(4.0, 4.0), vec2(42.0, 16.0));
        painter.rect_filled(badge, 2.0, palette.raised);
        painter.rect_stroke(
            badge,
            2.0,
            Stroke::new(1.0, palette.warn),
            StrokeKind::Inside,
        );
        painter.text(
            badge.center(),
            Align2::CENTER_CENTER,
            "Draft",
            FontId::proportional(9.5),
            palette.warn,
        );
    }
    if selected {
        painter.rect_stroke(
            rect.expand(1.0),
            3.0,
            Stroke::new(1.5, palette.accent),
            StrokeKind::Outside,
        );
    }
}

/// A live preview card for the graphics dialog. Returns the inner image rectangle.
pub fn preview_card(
    ui: &mut Ui,
    g: &GraphicsInset,
    texture: Option<egui::TextureId>,
    palette: &Palette,
) -> Rect {
    let card_w = ui.available_width().max(200.0);
    let card_h = 150.0;
    let (card, _) = ui.allocate_exact_size(vec2(card_w, card_h), egui::Sense::hover());
    ui.painter().rect_filled(card, 4.0, palette.page);
    ui.painter().rect_stroke(
        card,
        4.0,
        Stroke::new(1.0, palette.page_edge),
        StrokeKind::Inside,
    );
    let inner = card.shrink(10.0);
    let (w_em, h_em) = display_size_em(g);
    let aspect = w_em / h_em.max(0.01);
    let mut w = inner.width();
    let mut h = w / aspect.max(0.01);
    if h > inner.height() {
        h = inner.height();
        w = h * aspect;
    }
    let target = Rect::from_center_size(inner.center(), vec2(w.max(8.0), h.max(8.0)));
    let painter = ui.painter().with_clip_rect(card);
    paint_graphic(ui, &painter, target, g, texture, palette, false);
    target
}

/// Helper used by the editor to parse a `BoundingBox` option into four numbers.
pub fn parse_bbox(raw: &str) -> [String; 4] {
    let parts: Vec<&str> = raw.split_whitespace().collect();
    let mut out: [String; 4] = [
        parts.first().copied().unwrap_or("0bp").to_string(),
        parts.get(1).copied().unwrap_or("0bp").to_string(),
        parts.get(2).copied().unwrap_or("0bp").to_string(),
        parts.get(3).copied().unwrap_or("0bp").to_string(),
    ];
    for (slot, p) in out.iter_mut().zip(parts.iter()) {
        *slot = (*p).to_string();
    }
    out
}

/// Position of the lower left corner of a bounding box, used by "Get from File".
pub fn bbox_from_dimensions(dims: Option<(u32, u32)>) -> Option<String> {
    let (w, h) = dims?;
    Some(format!("0bp 0bp {w}bp {h}bp"))
}

/// Unused point helper kept public for callers that draw selection markers.
pub fn rect_from_points(a: Pos2, b: Pos2) -> Rect {
    Rect::from_two_pos(a, b)
}

// =============================================================================================
// Asset loading, caching and picked-image plumbing (shared by desktop and web)

use std::path::{Component, Path};

use crate::{DialogKind, GraphicsTarget, LatexApp, OpenedFile};

fn relative_path(base: &Path, target: &Path) -> Option<String> {
    let base: Vec<Component<'_>> = base.components().collect();
    let target: Vec<Component<'_>> = target.components().collect();
    let mut common = 0usize;
    while common < base.len() && common < target.len() && base[common] == target[common] {
        common += 1;
    }
    if common == 0 {
        return None;
    }
    let mut parts: Vec<String> = Vec::new();
    for comp in &base[common..] {
        if matches!(comp, Component::Normal(_)) {
            parts.push("..".to_string());
        }
    }
    for comp in &target[common..] {
        if let Component::Normal(s) = comp {
            parts.push(s.to_string_lossy().to_string());
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join("/"))
    }
}

impl LatexApp {
    pub(crate) fn read_asset_bytes(&self, name: &str) -> Option<Vec<u8>> {
        if let Some(bytes) = self.image_assets.get(name) {
            return Some(bytes.clone());
        }
        if let Some(bytes) = self.backend.read_asset(name) {
            return Some(bytes);
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(dir) = self.path.as_deref().and_then(Path::parent) {
            if let Ok(bytes) = std::fs::read(dir.join(name)) {
                return Some(bytes);
            }
        }
        None
    }

    /// Load and cache an image from bytes or the document's asset resolver.
    pub(crate) fn ensure_image_loaded(&mut self, ctx: &egui::Context, name: &str) -> bool {
        if let Some(entry) = self.image_textures.get(name)
            && (entry.texture.is_some() || entry.hash != 0)
        {
            return entry.texture.is_some();
        }
        let Some(bytes) = self.read_asset_bytes(name) else {
            return false;
        };
        let hash = hash_bytes(&bytes);
        if let Some(entry) = self.image_textures.get(name)
            && entry.hash == hash
        {
            return entry.texture.is_some();
        }
        if let Some((w, h, color)) = decode_image(&bytes) {
            register_dimensions(name, w, h);
            let inverted_color = invert_color_image(&color);
            let texture = load_texture(ctx, name, color);
            let inverted = load_texture(ctx, &format!("{name}:inverted"), inverted_color);
            self.image_textures.insert(
                name.to_string(),
                ImageEntry {
                    hash,
                    texture: Some(texture),
                    inverted: Some(inverted),
                    dims: Some((w, h)),
                },
            );
            true
        } else {
            self.image_textures.insert(
                name.to_string(),
                ImageEntry {
                    hash,
                    texture: None,
                    inverted: None,
                    dims: None,
                },
            );
            false
        }
    }

    /// Load textures and intrinsic sizes for every graphic referenced by the document.
    pub(crate) fn prepare_graphics(&mut self, ctx: &egui::Context) {
        let assets = latexcraft_core::referenced_files(&self.doc);
        for name in assets {
            if self.image_textures.contains_key(&name) {
                continue;
            }
            self.ensure_image_loaded(ctx, &name);
        }
        if matches!(self.dialog, Some(DialogKind::Graphics)) {
            let name = self.graphics_name.trim().to_string();
            if !name.is_empty() && !self.image_textures.contains_key(&name) {
                self.ensure_image_loaded(ctx, &name);
            }
        }
    }

    pub(crate) fn apply_picked_include(&mut self, file: OpenedFile) {
        let mut name = file.name.clone();
        if let Some(abs) = file.path.as_ref() {
            if let Some(doc_dir) = self.path.as_deref().and_then(Path::parent) {
                if let (Ok(abs), Ok(doc_dir)) = (abs.canonicalize(), doc_dir.canonicalize()) {
                    if let Ok(rel) = abs.strip_prefix(&doc_dir) {
                        name = rel.to_string_lossy().replace('\\', "/");
                    } else if let Some(rel) = relative_path(&doc_dir, &abs) {
                        name = rel;
                    }
                }
            }
        }
        self.image_assets
            .insert(format!("__include__:{name}"), file.bytes.clone());
        self.backend.store_asset(&name, &file.bytes);
        if matches!(self.dialog, Some(crate::DialogKind::Include)) {
            self.include_name = name.clone();
        }
        if matches!(self.dialog, Some(crate::DialogKind::External)) {
            self.external_filename = name.clone();
        }
        self.status = format!("Selected include file {name}");
    }

    pub(crate) fn apply_picked_image(&mut self, ctx: &egui::Context, file: OpenedFile) {
        let mut name = file.name.clone();
        if let Some(abs) = file.path.as_ref() {
            if let Some(doc_dir) = self.path.as_deref().and_then(Path::parent) {
                if let (Ok(abs), Ok(doc_dir)) = (abs.canonicalize(), doc_dir.canonicalize()) {
                    if let Ok(rel) = abs.strip_prefix(&doc_dir) {
                        name = rel.to_string_lossy().replace('\\', "/");
                    } else if let Some(rel) = relative_path(&doc_dir, &abs) {
                        name = rel;
                    }
                }
            } else {
                name = file.name.clone();
            }
        }
        if name.trim().is_empty() {
            name = "image".to_string();
        }
        self.image_assets.insert(name.clone(), file.bytes.clone());
        self.backend.store_asset(&name, &file.bytes);
        self.image_textures.remove(&name);
        clear_dimensions();
        self.ensure_image_loaded(ctx, &name);
        if matches!(self.dialog, Some(DialogKind::Graphics)) {
            self.graphics_name = name.clone();
            self.graphics_tab = 0;
            if let Some((w, h)) = image_dimensions(&name) {
                // Fill in a bounding box only when the user had not set one.
                if self
                    .graphics_bbox
                    .iter()
                    .all(|v| v.trim() == "0bp" || v.trim().is_empty())
                {
                    self.graphics_bbox = [
                        "0bp".to_string(),
                        "0bp".to_string(),
                        format!("{w}bp"),
                        format!("{h}bp"),
                    ];
                }
            }
        }
        self.status = format!("Selected image {name}");
    }

    /// Open the graphics dialog for an existing inset in a top-level block or table cell.
    pub(crate) fn open_graphics_edit(
        &mut self,
        path: Vec<usize>,
        cell: Option<(usize, usize, usize)>,
        index: usize,
    ) {
        let g = self.formula_block(&path, cell).and_then(|b| {
            b.runs.get(index).and_then(|r| match r {
                crate::Inline::Graphics(g) => Some(g.clone()),
                _ => None,
            })
        });
        let Some(g) = g else { return };
        let target = GraphicsTarget { path, cell, index };
        crate::dialogs::open_graphics_fields(self, &g, Some(target), Some(&g));
        self.dialog = Some(DialogKind::Graphics);
    }

    pub(crate) fn graphics_texture_for(
        &self,
        name: &str,
        invert: bool,
        dark: bool,
    ) -> Option<egui::TextureId> {
        let entry = self.image_textures.get(name)?;
        let texture = if invert && dark {
            entry.inverted.as_ref().or(entry.texture.as_ref())
        } else {
            entry.texture.as_ref()
        };
        texture.map(|t| t.id())
    }
}
