//! LaTeX math rendering for the editor: StoryTold/GridCraft's RaTeX painter adapted to
//! LaTeXCraft's fonts and palette. Equations are laid out once per source (cached) and painted
//! as glyphs, rules and vector paths.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use eframe::egui;
use egui::epaint::{Mesh, PathShape, PathStroke};
use egui::{
    Color32, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2, Rect, Stroke,
    StrokeKind, Vec2, pos2, vec2,
};
use latexcraft_math::{Face, Item, MathError, MathList, PathCmd};

const MATH: &str = "lc-math";
const MATH_ITALIC: &str = "lc-math-italic";
const MATH_BOLD: &str = "lc-math-bold";
pub const BOLD: &str = "lc-bold";
const SENTINEL: char = '\u{FFFC}';

/// Install the bundled MathJax math faces (OFL-1.1) into egui under our math families.
pub fn install_fonts(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let add = |defs: &mut FontDefinitions, key: &str, bytes: &'static [u8]| {
        defs.font_data
            .insert(key.to_string(), Arc::new(FontData::from_static(bytes)));
    };
    add(
        &mut defs,
        "mathjax-main",
        include_bytes!("../assets/fonts/MathJax_Main-Regular.otf"),
    );
    add(
        &mut defs,
        "mathjax-main-bold",
        include_bytes!("../assets/fonts/MathJax_Main-Bold.otf"),
    );
    add(
        &mut defs,
        "mathjax-main-italic",
        include_bytes!("../assets/fonts/MathJax_Main-Italic.otf"),
    );
    add(
        &mut defs,
        "mathjax-math-italic",
        include_bytes!("../assets/fonts/MathJax_Math-Italic.otf"),
    );
    add(
        &mut defs,
        "mathjax-math-bolditalic",
        include_bytes!("../assets/fonts/MathJax_Math-BoldItalic.otf"),
    );
    add(
        &mut defs,
        "mathjax-ams",
        include_bytes!("../assets/fonts/MathJax_AMS-Regular.otf"),
    );
    add(
        &mut defs,
        "mathjax-caligraphic",
        include_bytes!("../assets/fonts/MathJax_Caligraphic-Regular.otf"),
    );
    add(
        &mut defs,
        "mathjax-fraktur",
        include_bytes!("../assets/fonts/MathJax_Fraktur-Regular.otf"),
    );
    add(
        &mut defs,
        "mathjax-size1",
        include_bytes!("../assets/fonts/MathJax_Size1-Regular.otf"),
    );
    add(
        &mut defs,
        "mathjax-size2",
        include_bytes!("../assets/fonts/MathJax_Size2-Regular.otf"),
    );
    add(
        &mut defs,
        "mathjax-size3",
        include_bytes!("../assets/fonts/MathJax_Size3-Regular.otf"),
    );
    add(
        &mut defs,
        "mathjax-size4",
        include_bytes!("../assets/fonts/MathJax_Size4-Regular.otf"),
    );
    add(
        &mut defs,
        "lc-bold-face",
        include_bytes!("../assets/fonts/DejaVuSans-Bold.ttf"),
    );

    let common = [
        "mathjax-main",
        "mathjax-ams",
        "mathjax-caligraphic",
        "mathjax-fraktur",
        "mathjax-size1",
        "mathjax-size2",
        "mathjax-size3",
        "mathjax-size4",
    ];
    let italic = [
        "mathjax-math-italic",
        "mathjax-main-italic",
        "mathjax-main",
        "mathjax-ams",
        "mathjax-size1",
        "mathjax-size2",
        "mathjax-size3",
        "mathjax-size4",
    ];
    let bold = [
        "mathjax-main-bold",
        "mathjax-math-bolditalic",
        "mathjax-main",
        "mathjax-ams",
        "mathjax-size1",
        "mathjax-size2",
        "mathjax-size3",
        "mathjax-size4",
    ];
    defs.families.insert(
        FontFamily::Name(MATH.into()),
        common.iter().map(|s| s.to_string()).collect(),
    );
    defs.families.insert(
        FontFamily::Name(MATH_ITALIC.into()),
        italic.iter().map(|s| s.to_string()).collect(),
    );
    defs.families.insert(
        FontFamily::Name(MATH_BOLD.into()),
        bold.iter().map(|s| s.to_string()).collect(),
    );
    let mut bold_family = vec!["lc-bold-face".to_string()];
    if let Some(fallback) = defs.families.get(&FontFamily::Proportional).cloned() {
        bold_family.extend(fallback);
    }
    defs.families
        .insert(FontFamily::Name(BOLD.into()), bold_family);
    // Let ordinary text fall back to the math fonts for symbols it lacks.
    for family in [FontFamily::Proportional, FontFamily::Monospace] {
        let list = defs.families.entry(family).or_default();
        for name in ["mathjax-main", "mathjax-ams"] {
            if !list.iter().any(|n| n == name) {
                list.push(name.to_string());
            }
        }
    }
    ctx.set_fonts(defs);
}

fn family(face: Face) -> FontFamily {
    FontFamily::Name(
        match face {
            Face::Roman | Face::Large(_) => MATH,
            Face::Italic => MATH_ITALIC,
            Face::Bold | Face::BoldItalic => MATH_BOLD,
            Face::Sans | Face::SansBold | Face::SansItalic => MATH,
            Face::Mono => MATH,
        }
        .into(),
    )
}

/// The LaTeX source with LyX formula delimiters and non-typesetting wrappers removed.
pub fn clean_source(source: &str) -> String {
    let mut s = source.trim().to_string();
    // Strip delimiters and display environments (possibly nested awkwardly by LyX imports).
    for _ in 0..4 {
        let t = s.trim();
        let next = if t.starts_with("$$") && t.ends_with("$$") && t.len() >= 4 {
            t[2..t.len() - 2].trim().to_string()
        } else if t.starts_with('$') && t.ends_with('$') && t.len() >= 2 {
            t[1..t.len() - 1].trim().to_string()
        } else if t.starts_with("\\(") && t.ends_with("\\)") && t.len() >= 4 {
            t[2..t.len() - 2].trim().to_string()
        } else if t.starts_with("\\[") && t.ends_with("\\]") && t.len() >= 4 {
            t[2..t.len() - 2].trim().to_string()
        } else if let Some(rest) = t.strip_prefix("\\begin{") {
            if let Some(close) = rest.find('}') {
                let env = &rest[..close];
                let display = matches!(
                    env,
                    "equation"
                        | "equation*"
                        | "align"
                        | "align*"
                        | "aligned"
                        | "gather"
                        | "gather*"
                        | "multline"
                        | "multline*"
                        | "eqnarray"
                        | "eqnarray*"
                        | "displaymath"
                        | "math"
                        | "flalign"
                        | "flalign*"
                        | "alignat"
                        | "alignat*"
                );
                let end = format!("\\end{{{env}}}");
                if display && t.ends_with(&end) {
                    let inner_start = "\\begin{".len() + close + 1;
                    t[inner_start..t.len() - end.len()].trim().to_string()
                } else {
                    break;
                }
            } else {
                break;
            }
        } else {
            break;
        };
        if next == s {
            break;
        }
        s = next;
    }
    // Remove \label{...} (LyX keeps the equation label inside the formula source).
    let mut out = String::with_capacity(s.len());
    let chars: Vec<char> = s.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        if chars[i] == '\\' {
            let is_label = chars
                .get(i + 1..i + 7)
                .is_some_and(|w| w.iter().collect::<String>() == "label{");
            if is_label {
                i += 7;
                let mut depth = 1usize;
                while i < chars.len() && depth > 0 {
                    match chars[i] {
                        '{' => depth += 1,
                        '}' => depth -= 1,
                        _ => {}
                    }
                    i += 1;
                }
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out.trim().to_string()
}

/// Whether a LyX formula source is a displayed (rather than inline) equation.
pub fn is_display_source(source: &str) -> bool {
    let t = source.trim();
    t.starts_with("\\[")
        || t.starts_with("$$")
        || t.starts_with("\\begin{equation")
        || t.starts_with("\\begin{align")
        || t.starts_with("\\begin{gather")
        || t.starts_with("\\begin{multline")
        || t.starts_with("\\begin{eqnarray")
        || t.starts_with("\\begin{displaymath")
        || t.starts_with("\\begin{flalign")
}

type Cache = Mutex<HashMap<String, Result<Arc<MathList>, MathError>>>;

fn cache() -> &'static Cache {
    static CACHE: OnceLock<Cache> = OnceLock::new();
    CACHE.get_or_init(|| Mutex::new(HashMap::new()))
}

/// Lay out `source`, cached by the cleaned LaTeX text.
pub fn layout_cached(source: &str) -> Result<Arc<MathList>, MathError> {
    let cleaned = clean_source(source);
    if let Ok(c) = cache().lock() {
        if let Some(found) = c.get(&cleaned) {
            return found.clone();
        }
    }
    let result = latexcraft_math::layout(&cleaned).map(Arc::new);
    if let Ok(mut c) = cache().lock() {
        if c.len() > 512 {
            c.clear();
        }
        c.insert(cleaned, result.clone());
    }
    result
}

/// Laid-out size in pixels at `scale` pixels per em.
pub fn pixel_size(list: &MathList, scale: f32) -> Vec2 {
    vec2(
        (list.width * scale).max(1.0),
        (list.total_height() * scale).max(1.0),
    )
}

/// Reserve the placeholder widths in a text layout.
pub fn placeholder_text(width_px: f32, sentinel_w: f32, space_w: f32) -> String {
    let remaining = (width_px - sentinel_w).max(0.0);
    let n = if space_w > 0.1 {
        (remaining / space_w).floor() as usize
    } else {
        0
    };
    let mut s = String::new();
    s.push(SENTINEL);
    for _ in 0..n {
        s.push(' ');
    }
    s
}

pub fn sentinel() -> char {
    SENTINEL
}

// =============================================================================================
// Painter (adapted from GridCraft's equation painter)

const MAX_FILL_POINTS: usize = 4000;

/// Paints `list` with its top-left at `o`, at `s` screen pixels per em.
pub fn paint_at(p: &Painter, o: Pos2, list: &MathList, ink: Color32, s: f32) {
    if s < 0.05 {
        return;
    }
    let col = |c: Option<[u8; 3]>| c.map_or(ink, |[r, g, b]| Color32::from_rgb(r, g, b));
    for item in &list.items {
        match item {
            Item::Glyph(g) => {
                let color = col(g.color);
                let (x, baseline) = (o.x + g.x * s, o.y + g.y * s);
                let large = matches!(g.face, Face::Large(_));
                let px = if large {
                    (g.height + g.depth) * s
                } else {
                    g.size * s
                }
                .clamp(0.0, 4000.0);
                if px < 1.0 {
                    continue;
                }
                let font = FontId::new(px, family(g.face));
                let ch = if renders(p, &font, g.ch) {
                    Some(g.ch)
                } else {
                    g.alt.filter(|a| renders(p, &font, *a))
                };
                let Some(ch) = ch else {
                    unknown_box(
                        p,
                        Rect::from_min_max(
                            pos2(x, baseline - g.height * s),
                            pos2(x + g.width.max(0.3) * s, baseline + g.depth * s),
                        ),
                        color,
                    );
                    continue;
                };
                let galley = p.layout_no_wrap(ch.to_string(), font, color);
                let ascent = galley
                    .rows
                    .first()
                    .and_then(|row| row.glyphs.first().map(|gl| row.pos.y + gl.pos.y))
                    .unwrap_or(px * 0.8);
                let (gx, gy) = if large {
                    let mid = o.y + (g.y - (g.height - g.depth) / 2.0) * s;
                    (
                        x + (g.width * s - galley.size().x) / 2.0,
                        mid + 0.25 * px - ascent,
                    )
                } else {
                    (x, baseline - ascent)
                };
                p.galley(pos2(gx, gy), galley, color);
            }
            Item::Rule(rule) => {
                let h = if rule.height > 0.0 {
                    (rule.height * s).max(1.0)
                } else {
                    0.0
                };
                let w = if rule.width > 0.0 {
                    (rule.width * s).max(1.0)
                } else {
                    0.0
                };
                if w > 0.0 && h > 0.0 {
                    p.rect_filled(
                        Rect::from_min_size(pos2(o.x + rule.x * s, o.y + rule.y * s), vec2(w, h)),
                        0.0,
                        col(rule.color),
                    );
                }
            }
            Item::Path(path) => {
                let at = pos2(o.x + path.x * s, o.y + path.y * s);
                let color = col(path.color);
                for sub in flatten(&path.commands, at, s) {
                    if path.fill && sub.len() >= 3 && sub.len() <= MAX_FILL_POINTS {
                        p.add(fill_polygon(&sub, color));
                    } else if sub.len() >= 2 {
                        p.add(PathShape::line(sub, PathStroke::new(1.0, color)));
                    }
                }
            }
        }
    }
}

pub fn fit(list: &MathList, r: Rect, pad: f32) -> f32 {
    let (w, h) = (list.width.max(0.01), list.total_height().max(0.01));
    let s = ((r.width() - 2.0 * pad) / w).min((r.height() - 2.0 * pad) / h);
    if s.is_finite() {
        s.clamp(0.0, 4000.0)
    } else {
        0.0
    }
}

/// Paints `list` centred in `r` at the largest scale that fits inside `pad`.
pub fn paint_fitted(p: &Painter, r: Rect, list: &MathList, ink: Color32, pad: f32) -> f32 {
    let s = fit(list, r, pad);
    paint_at(
        p,
        r.center() - vec2(list.width, list.total_height()) * s / 2.0,
        list,
        ink,
        s,
    );
    s
}

pub fn renders(p: &Painter, font: &FontId, c: char) -> bool {
    if p.ctx().fonts_mut(|f| f.has_glyph(font, c)) {
        return true;
    }
    let uv = |c: char| {
        let g = p.layout_no_wrap(c.to_string(), font.clone(), Color32::WHITE);
        g.rows
            .first()
            .and_then(|r| r.glyphs.first().map(|gl| gl.uv_rect))
    };
    let Some(mine) = uv(c) else { return false };
    if mine.is_nothing() {
        return false;
    }
    ['\u{25FB}', '?']
        .iter()
        .all(|r| *r == c || uv(*r) != Some(mine))
}

fn unknown_box(p: &Painter, r: Rect, color: Color32) {
    if r.width() < 4.0 || r.height() < 4.0 {
        p.rect_filled(r, 0.0, color.gamma_multiply(0.4));
        return;
    }
    p.rect_stroke(
        r.shrink(0.5),
        0.0,
        Stroke::new(1.0, color),
        StrokeKind::Inside,
    );
    let size = (r.height() * 0.6).min(r.width() * 0.9).max(4.0);
    p.text(
        r.center(),
        egui::Align2::CENTER_CENTER,
        "?",
        FontId::new(size, FontFamily::Name(MATH.into())),
        color,
    );
}

fn flatten(cmds: &[PathCmd], at: Pos2, s: f32) -> Vec<Vec<Pos2>> {
    let pt = |x: f32, y: f32| pos2(at.x + x * s, at.y + y * s);
    let mut out: Vec<Vec<Pos2>> = Vec::new();
    let mut cur: Vec<Pos2> = Vec::new();
    for c in cmds {
        match *c {
            PathCmd::MoveTo(x, y) => {
                if cur.len() > 1 {
                    out.push(std::mem::take(&mut cur));
                }
                cur.clear();
                cur.push(pt(x, y));
            }
            PathCmd::LineTo(x, y) => cur.push(pt(x, y)),
            PathCmd::QuadTo(x1, y1, x, y) => {
                let p0 = cur.last().copied().unwrap_or(pt(x1, y1));
                let (c1, p1) = (pt(x1, y1), pt(x, y));
                for k in 1..=8 {
                    let t = k as f32 / 8.0;
                    let u = 1.0 - t;
                    cur.push(pos2(
                        u * u * p0.x + 2.0 * u * t * c1.x + t * t * p1.x,
                        u * u * p0.y + 2.0 * u * t * c1.y + t * t * p1.y,
                    ));
                }
            }
            PathCmd::CubicTo(x1, y1, x2, y2, x, y) => {
                let p0 = cur.last().copied().unwrap_or(pt(x1, y1));
                let (c1, c2, p1) = (pt(x1, y1), pt(x2, y2), pt(x, y));
                for k in 1..=10 {
                    let t = k as f32 / 10.0;
                    let u = 1.0 - t;
                    let (a, b, c, d) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
                    cur.push(pos2(
                        a * p0.x + b * c1.x + c * c2.x + d * p1.x,
                        a * p0.y + b * c1.y + c * c2.y + d * p1.y,
                    ));
                }
            }
            PathCmd::Close => {
                if cur.len() > 1 {
                    out.push(std::mem::take(&mut cur));
                }
            }
        }
    }
    if cur.len() > 1 {
        out.push(cur);
    }
    out
}

fn fill_polygon(pts: &[Pos2], color: Color32) -> Mesh {
    let mut mesh = Mesh::default();
    let mut pts: Vec<Pos2> = pts.to_vec();
    pts.dedup_by(|a, b| (*a - *b).length_sq() < 1e-6);
    if pts.len() > 2
        && pts
            .first()
            .zip(pts.last())
            .is_some_and(|(a, b)| (*a - *b).length_sq() < 1e-6)
    {
        pts.pop();
    }
    for q in &pts {
        mesh.colored_vertex(*q, color);
    }
    for [a, b, c] in triangulate(&pts) {
        mesh.add_triangle(a as u32, b as u32, c as u32);
    }
    mesh
}

fn cross(o: Pos2, a: Pos2, b: Pos2) -> f32 {
    (a.x - o.x) * (b.y - o.y) - (a.y - o.y) * (b.x - o.x)
}

fn triangulate(pts: &[Pos2]) -> Vec<[usize; 3]> {
    let n = pts.len();
    if n < 3 {
        return vec![];
    }
    let area: f32 = (0..n)
        .map(|i| {
            cross(
                Pos2::ZERO,
                pts.get(i).copied().unwrap_or_default(),
                pts.get((i + 1) % n).copied().unwrap_or_default(),
            )
        })
        .sum();
    let ccw = area > 0.0;
    let at = |i: usize| pts.get(i).copied().unwrap_or_default();
    let mut idx: Vec<usize> = (0..n).collect();
    let mut tris = Vec::with_capacity(n);
    let mut guard = 0usize;
    while idx.len() > 3 && guard < n * n {
        guard += 1;
        let m = idx.len();
        let mut clipped = false;
        for k in 0..m {
            let (ia, ib, ic) = (
                idx.get((k + m - 1) % m).copied().unwrap_or(0),
                idx.get(k).copied().unwrap_or(0),
                idx.get((k + 1) % m).copied().unwrap_or(0),
            );
            let (a, b, c) = (at(ia), at(ib), at(ic));
            let turn = cross(a, b, c);
            if (turn > 0.0) != ccw || turn.abs() < 1e-9 {
                continue;
            }
            let inside = idx.iter().any(|&j| {
                if j == ia || j == ib || j == ic {
                    return false;
                }
                let q = at(j);
                let (d1, d2, d3) = (cross(a, b, q), cross(b, c, q), cross(c, a, q));
                if ccw {
                    d1 >= 0.0 && d2 >= 0.0 && d3 >= 0.0
                } else {
                    d1 <= 0.0 && d2 <= 0.0 && d3 <= 0.0
                }
            });
            if inside {
                continue;
            }
            tris.push([ia, ib, ic]);
            idx.remove(k);
            clipped = true;
            break;
        }
        if !clipped {
            break;
        }
    }
    if let Some((&first, rest)) = idx.split_first() {
        for w in rest.windows(2) {
            if let [b, c] = *w {
                tris.push([first, b, c]);
            }
        }
    }
    tris
}

/// Paint the equation dialog preview card.
pub fn preview(ui: &mut egui::Ui, source: &str, palette: &crate::theme::Palette) {
    let (card, _) = ui.allocate_exact_size(vec2(ui.available_width(), 96.0), egui::Sense::hover());
    ui.painter().rect_filled(card, 4.0, palette.page);
    ui.painter().rect_stroke(
        card,
        4.0,
        Stroke::new(1.0, palette.page_edge),
        StrokeKind::Inside,
    );
    let trimmed = clean_source(source);
    if trimmed.is_empty() {
        ui.painter().text(
            card.center(),
            egui::Align2::CENTER_CENTER,
            "Preview",
            FontId::proportional(12.0),
            palette.faint,
        );
        return;
    }
    match layout_cached(source) {
        Ok(list) if !list.items.is_empty() => {
            let scale = fit(&list, card, 10.0).min(26.0);
            let o = card.center() - vec2(list.width, list.total_height()) * scale / 2.0;
            paint_at(
                &ui.painter().with_clip_rect(card),
                o,
                &list,
                palette.text,
                scale,
            );
        }
        Err(err) => {
            ui.painter().text(
                card.center(),
                egui::Align2::CENTER_CENTER,
                format!("Error: {}", err.message),
                FontId::proportional(12.0),
                palette.bad,
            );
        }
        Ok(_) => {}
    }
}
