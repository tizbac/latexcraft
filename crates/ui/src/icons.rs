//! Toolbar icons drawn as small vector glyphs in the style of LyX's classic toolbars.

use eframe::egui::{
    self, Align2, Color32, FontFamily, FontId, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, pos2,
};

use crate::theme::Palette;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    New,
    Open,
    Save,
    Pdf,
    Undo,
    Redo,
    Find,
    Emph,
    Bold,
    Noun,
    Code,
    Underline,
    Strike,
    Math,
    DisplayMath,
    Table,
    Graphics,
    Link,
    Footnote,
    Tex,
    Bullets,
    Numbers,
    Section,
    SectionStar,
    Subsection,
    SubsectionStar,
    Subsubsection,
    Paragraph,
    Quote,
    NewParagraph,
    Outline,
    Source,
    Messages,
    AlignLeft,
    AlignCenter,
    AlignRight,
    Indent,
    Outdent,
}

/// An icon toolbar button with a tooltip and accessible label.
pub fn icon_button(
    ui: &mut Ui,
    icon: Icon,
    label: &str,
    tip: &str,
    active: bool,
    enabled: bool,
    palette: &Palette,
) -> bool {
    let sense = if enabled {
        Sense::click()
    } else {
        Sense::hover()
    };
    let (rect, response) = ui.allocate_exact_size(egui::vec2(27.0, 25.0), sense);
    let response = response.on_hover_text(tip);
    if enabled && (response.hovered() || response.is_pointer_button_down_on()) {
        let fill = if response.is_pointer_button_down_on() {
            palette.pressed
        } else if active {
            palette.accent_soft
        } else {
            palette.hover
        };
        ui.painter().rect_filled(rect, 4.0, fill);
    } else if active {
        ui.painter().rect_filled(rect, 4.0, palette.accent_soft);
    }
    if response.has_focus() {
        ui.painter().rect_stroke(
            rect.shrink(1.0),
            4.0,
            Stroke::new(1.0, palette.accent),
            StrokeKind::Inside,
        );
    }
    let ink = if !enabled {
        palette.faint
    } else if active {
        palette.accent
    } else {
        palette.text
    };
    let ir = Rect::from_center_size(rect.center(), egui::vec2(17.0, 17.0));
    paint_icon(&ui.painter().with_clip_rect(rect), icon, ir, ink);
    // AccessKit / keyboard focus metadata.
    response.widget_info(|| egui::WidgetInfo::selected(egui::Role::Button, enabled, active, label));
    response.clicked() && enabled
}

fn p(r: Rect, x: f32, y: f32) -> Pos2 {
    pos2(r.min.x + r.width() * x, r.min.y + r.height() * y)
}

fn poly(painter: &egui::Painter, pts: &[Pos2], stroke: Stroke) {
    for w in pts.windows(2) {
        painter.line_segment([w[0], w[1]], stroke);
    }
}

fn rect(painter: &egui::Painter, a: Pos2, b: Pos2, stroke: Stroke) {
    painter.rect_stroke(Rect::from_two_pos(a, b), 1.0, stroke, StrokeKind::Inside);
}

fn text(painter: &egui::Painter, at: Pos2, s: &str, size: f32, color: Color32, mono: bool) {
    let family = if mono {
        FontFamily::Monospace
    } else {
        FontFamily::Proportional
    };
    painter.text(
        at,
        Align2::CENTER_CENTER,
        s,
        FontId::new(size, family),
        color,
    );
}

fn math_text(painter: &egui::Painter, at: Pos2, s: &str, size: f32, color: Color32) {
    painter.text(
        at,
        Align2::CENTER_CENTER,
        s,
        FontId::new(size, FontFamily::Name("lc-math".into())),
        color,
    );
}

fn paint_icon(painter: &egui::Painter, icon: Icon, r: Rect, ink: Color32) {
    let st = Stroke::new(1.35, ink);
    let thin = Stroke::new(1.05, ink);
    match icon {
        Icon::New => {
            poly(
                painter,
                &[
                    p(r, 0.28, 0.1),
                    p(r, 0.72, 0.1),
                    p(r, 0.72, 0.28),
                    p(r, 0.86, 0.28),
                    p(r, 0.86, 0.9),
                    p(r, 0.28, 0.9),
                    p(r, 0.28, 0.1),
                ],
                st,
            );
            poly(
                painter,
                &[p(r, 0.72, 0.1), p(r, 0.72, 0.28), p(r, 0.86, 0.28)],
                thin,
            );
            poly(painter, &[p(r, 0.5, 0.48), p(r, 0.5, 0.72)], thin);
            poly(painter, &[p(r, 0.38, 0.6), p(r, 0.62, 0.6)], thin);
        }
        Icon::Open => {
            poly(
                painter,
                &[
                    p(r, 0.08, 0.32),
                    p(r, 0.38, 0.32),
                    p(r, 0.46, 0.42),
                    p(r, 0.9, 0.42),
                    p(r, 0.82, 0.86),
                    p(r, 0.16, 0.86),
                    p(r, 0.08, 0.32),
                ],
                st,
            );
            poly(painter, &[p(r, 0.08, 0.32), p(r, 0.76, 0.32)], thin);
        }
        Icon::Save => {
            poly(
                painter,
                &[
                    p(r, 0.16, 0.14),
                    p(r, 0.78, 0.14),
                    p(r, 0.88, 0.26),
                    p(r, 0.88, 0.88),
                    p(r, 0.12, 0.88),
                    p(r, 0.12, 0.2),
                    p(r, 0.16, 0.14),
                ],
                st,
            );
            rect(painter, p(r, 0.28, 0.14), p(r, 0.68, 0.38), thin);
            rect(painter, p(r, 0.26, 0.58), p(r, 0.74, 0.88), thin);
            poly(painter, &[p(r, 0.38, 0.14), p(r, 0.38, 0.3)], thin);
        }
        Icon::Pdf => {
            poly(
                painter,
                &[
                    p(r, 0.24, 0.1),
                    p(r, 0.72, 0.1),
                    p(r, 0.82, 0.22),
                    p(r, 0.82, 0.9),
                    p(r, 0.24, 0.9),
                    p(r, 0.24, 0.1),
                ],
                st,
            );
            poly(
                painter,
                &[
                    p(r, 0.4, 0.44),
                    p(r, 0.4, 0.7),
                    p(r, 0.68, 0.57),
                    p(r, 0.4, 0.44),
                ],
                thin,
            );
            poly(painter, &[p(r, 0.36, 0.78), p(r, 0.7, 0.78)], thin);
        }
        Icon::Undo => {
            let pts: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let t = i as f32 / 10.0;
                    let ang = std::f32::consts::PI * (0.1 + 0.8 * t);
                    p(r, 0.5 - 0.28 * ang.cos(), 0.58 - 0.24 * ang.sin())
                })
                .collect();
            poly(painter, &pts, st);
            poly(
                painter,
                &[p(r, 0.24, 0.48), p(r, 0.14, 0.62), p(r, 0.31, 0.67)],
                st,
            );
            poly(
                painter,
                &[p(r, 0.78, 0.62), p(r, 0.7, 0.78), p(r, 0.52, 0.82)],
                thin,
            );
        }
        Icon::Redo => {
            let pts: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let t = i as f32 / 10.0;
                    let ang = std::f32::consts::PI * (0.1 + 0.8 * t);
                    p(r, 0.5 + 0.28 * ang.cos(), 0.58 - 0.24 * ang.sin())
                })
                .collect();
            poly(painter, &pts, st);
            poly(
                painter,
                &[p(r, 0.76, 0.48), p(r, 0.86, 0.62), p(r, 0.69, 0.67)],
                st,
            );
            poly(
                painter,
                &[p(r, 0.22, 0.62), p(r, 0.3, 0.78), p(r, 0.48, 0.82)],
                thin,
            );
        }
        Icon::Find => {
            painter.circle_stroke(p(r, 0.42, 0.42), r.width() * 0.22, st);
            painter.line_segment([p(r, 0.6, 0.6), p(r, 0.86, 0.86)], Stroke::new(1.7, ink));
        }
        Icon::Emph => {
            painter.line_segment([p(r, 0.56, 0.18), p(r, 0.42, 0.82)], Stroke::new(1.6, ink));
            painter.line_segment([p(r, 0.38, 0.18), p(r, 0.68, 0.18)], thin);
            painter.line_segment([p(r, 0.32, 0.82), p(r, 0.62, 0.82)], thin);
        }
        Icon::Bold => {
            text(painter, p(r, 0.5, 0.5), "B", 15.0, ink, false);
        }
        Icon::Noun => {
            text(painter, p(r, 0.5, 0.54), "Ab", 12.5, ink, false);
        }
        Icon::Code => {
            text(painter, p(r, 0.5, 0.52), "ab", 11.5, ink, true);
            painter.line_segment([p(r, 0.25, 0.82), p(r, 0.75, 0.82)], thin);
        }
        Icon::Underline => {
            text(painter, p(r, 0.5, 0.45), "U", 14.0, ink, false);
            painter.line_segment([p(r, 0.26, 0.82), p(r, 0.74, 0.82)], st);
        }
        Icon::Strike => {
            text(painter, p(r, 0.5, 0.5), "S", 14.0, ink, false);
            painter.line_segment([p(r, 0.22, 0.52), p(r, 0.78, 0.52)], st);
        }
        Icon::Math => {
            math_text(painter, p(r, 0.5, 0.5), "Σ", 15.0, ink);
        }
        Icon::DisplayMath => {
            math_text(painter, p(r, 0.46, 0.48), "∫", 15.5, ink);
            poly(
                painter,
                &[p(r, 0.74, 0.54), p(r, 0.74, 0.78), p(r, 0.84, 0.66)],
                thin,
            );
        }
        Icon::Table => {
            rect(painter, p(r, 0.14, 0.18), p(r, 0.86, 0.82), st);
            painter.line_segment([p(r, 0.14, 0.39), p(r, 0.86, 0.39)], thin);
            painter.line_segment([p(r, 0.14, 0.6), p(r, 0.86, 0.6)], thin);
            painter.line_segment([p(r, 0.38, 0.18), p(r, 0.38, 0.82)], thin);
            painter.line_segment([p(r, 0.62, 0.18), p(r, 0.62, 0.82)], thin);
        }
        Icon::Graphics => {
            rect(painter, p(r, 0.12, 0.2), p(r, 0.88, 0.8), st);
            poly(
                painter,
                &[
                    p(r, 0.18, 0.7),
                    p(r, 0.4, 0.44),
                    p(r, 0.55, 0.6),
                    p(r, 0.68, 0.48),
                    p(r, 0.82, 0.7),
                ],
                thin,
            );
            painter.circle_filled(p(r, 0.72, 0.33), r.width() * 0.06, ink);
        }
        Icon::Link => {
            rect(painter, p(r, 0.08, 0.38), p(r, 0.52, 0.62), st);
            rect(painter, p(r, 0.48, 0.38), p(r, 0.92, 0.62), st);
            painter.line_segment([p(r, 0.36, 0.5), p(r, 0.64, 0.5)], thin);
        }
        Icon::Footnote => {
            poly(
                painter,
                &[
                    p(r, 0.22, 0.1),
                    p(r, 0.66, 0.1),
                    p(r, 0.8, 0.24),
                    p(r, 0.8, 0.9),
                    p(r, 0.22, 0.9),
                    p(r, 0.22, 0.1),
                ],
                st,
            );
            text(painter, p(r, 0.58, 0.32), "1", 8.5, ink, false);
            painter.line_segment([p(r, 0.34, 0.52), p(r, 0.68, 0.52)], thin);
            painter.line_segment([p(r, 0.34, 0.68), p(r, 0.6, 0.68)], thin);
        }
        Icon::Tex => {
            text(painter, p(r, 0.5, 0.52), "TeX", 10.0, ink, false);
        }
        Icon::Bullets => {
            for y in [0.25, 0.5, 0.75] {
                painter.circle_filled(p(r, 0.2, y), 1.4, ink);
                painter.line_segment([p(r, 0.36, y), p(r, 0.86, y)], st);
            }
        }
        Icon::Numbers => {
            for (y, n) in [(0.24, "1"), (0.5, "2"), (0.76, "3")] {
                text(painter, p(r, 0.2, y), n, 7.0, ink, false);
                painter.line_segment([p(r, 0.38, y), p(r, 0.86, y)], st);
            }
        }
        Icon::Section => {
            text(painter, p(r, 0.5, 0.42), "S", 14.0, ink, false);
            painter.line_segment([p(r, 0.2, 0.82), p(r, 0.8, 0.82)], st);
        }
        Icon::Subsection => {
            text(painter, p(r, 0.5, 0.45), "s", 13.0, ink, false);
            painter.line_segment([p(r, 0.32, 0.82), p(r, 0.68, 0.82)], st);
        }
        Icon::SectionStar => {
            text(painter, p(r, 0.46, 0.42), "S*", 11.5, ink, false);
            painter.line_segment([p(r, 0.2, 0.82), p(r, 0.8, 0.82)], st);
        }
        Icon::SubsectionStar => {
            text(painter, p(r, 0.46, 0.45), "s*", 11.5, ink, false);
            painter.line_segment([p(r, 0.32, 0.82), p(r, 0.68, 0.82)], st);
        }
        Icon::Subsubsection => {
            text(painter, p(r, 0.5, 0.48), "ss", 11.0, ink, false);
            painter.line_segment([p(r, 0.4, 0.82), p(r, 0.6, 0.82)], st);
        }
        Icon::Paragraph => {
            text(painter, p(r, 0.5, 0.5), "¶", 14.0, ink, false);
        }
        Icon::Quote => {
            text(painter, p(r, 0.38, 0.42), "“", 17.0, ink, false);
            text(painter, p(r, 0.66, 0.58), "”", 17.0, ink, false);
        }
        Icon::NewParagraph => {
            text(painter, p(r, 0.42, 0.46), "¶", 12.5, ink, false);
            painter.line_segment([p(r, 0.72, 0.36), p(r, 0.72, 0.68)], st);
            painter.line_segment([p(r, 0.58, 0.52), p(r, 0.86, 0.52)], st);
        }
        Icon::Outline => {
            for (x, y, len) in [
                (0.18, 0.22, 0.7),
                (0.34, 0.46, 0.52),
                (0.34, 0.68, 0.52),
                (0.5, 0.84, 0.34),
            ] {
                painter.circle_filled(p(r, x - 0.04, y), 1.1, ink);
                painter.line_segment([p(r, x + 0.06, y), p(r, x + len * 0.55, y)], thin);
            }
        }
        Icon::Source => {
            poly(
                painter,
                &[p(r, 0.34, 0.28), p(r, 0.14, 0.5), p(r, 0.34, 0.72)],
                st,
            );
            poly(
                painter,
                &[p(r, 0.66, 0.28), p(r, 0.86, 0.5), p(r, 0.66, 0.72)],
                st,
            );
            painter.line_segment([p(r, 0.56, 0.2), p(r, 0.44, 0.8)], thin);
        }
        Icon::Messages => {
            rect(painter, p(r, 0.1, 0.18), p(r, 0.9, 0.74), st);
            poly(
                painter,
                &[p(r, 0.26, 0.74), p(r, 0.26, 0.88), p(r, 0.42, 0.74)],
                st,
            );
            painter.line_segment([p(r, 0.24, 0.38), p(r, 0.76, 0.38)], thin);
            painter.line_segment([p(r, 0.24, 0.54), p(r, 0.62, 0.54)], thin);
        }
        Icon::AlignLeft => {
            for (y, len) in [(0.24, 0.7), (0.42, 0.46), (0.6, 0.7), (0.78, 0.46)] {
                painter.line_segment([p(r, 0.14, y), p(r, 0.14 + len, y)], st);
            }
        }
        Icon::AlignCenter => {
            for (y, len) in [(0.24, 0.7), (0.42, 0.48), (0.6, 0.7), (0.78, 0.48)] {
                let x = 0.5 - len / 2.0;
                painter.line_segment([p(r, x, y), p(r, x + len, y)], st);
            }
        }
        Icon::AlignRight => {
            for (y, len) in [(0.24, 0.7), (0.42, 0.46), (0.6, 0.7), (0.78, 0.46)] {
                painter.line_segment([p(r, 0.86 - len, y), p(r, 0.86, y)], st);
            }
        }
        Icon::Indent => {
            for y in [0.24, 0.42, 0.6, 0.78] {
                let x0 = if y == 0.42 || y == 0.6 { 0.42 } else { 0.14 };
                painter.line_segment([p(r, x0, y), p(r, 0.86, y)], st);
            }
            poly(
                painter,
                &[p(r, 0.14, 0.42), p(r, 0.28, 0.51), p(r, 0.14, 0.6)],
                thin,
            );
        }
        Icon::Outdent => {
            for y in [0.24, 0.42, 0.6, 0.78] {
                let x0 = if y == 0.42 || y == 0.6 { 0.42 } else { 0.14 };
                painter.line_segment([p(r, x0, y), p(r, 0.86, y)], st);
            }
            poly(
                painter,
                &[p(r, 0.28, 0.42), p(r, 0.14, 0.51), p(r, 0.28, 0.6)],
                thin,
            );
        }
    }
}
