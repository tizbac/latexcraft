//! Mapping the Craft theme tokens onto egui colours for LaTeXCraft's LyX-style chrome.

use craft_theme::{Appearance, ColorToken, Contrast, Mode, Size, TextSize, builtins, resolve};
use egui::Color32;

#[derive(Clone)]
pub struct Palette {
    pub window: Color32,
    pub panel: Color32,
    pub chrome: Color32,
    pub page: Color32,
    pub page_edge: Color32,
    pub canvas: Color32,
    pub sunken: Color32,
    pub raised: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub faint: Color32,
    pub accent: Color32,
    pub accent_soft: Color32,
    pub on_accent: Color32,
    pub line: Color32,
    pub border: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    pub good: Color32,
    pub bad: Color32,
    pub warn: Color32,
    pub dark: bool,
}

fn rgba(res: &craft_theme::Resolved, path: &str, fallback: Color32) -> Color32 {
    ColorToken::from_path(path)
        .map(|t| {
            let [r, g, b, a] = res.tokens.color(t).0;
            Color32::from_rgba_unmultiplied(r, g, b, a)
        })
        .unwrap_or(fallback)
}

impl Palette {
    pub fn for_mode(dark: bool) -> Self {
        let theme = builtins()
            .iter()
            .find(|t| t.id.as_str() == "craft.adwaita")
            .or_else(|| builtins().first());
        let Some(theme) = theme else {
            return Self::fallback(dark);
        };
        let appearance = Appearance {
            mode: if dark { Mode::Dark } else { Mode::Light },
            contrast: Contrast::Standard,
            size: Size::Compact,
            text_size: TextSize::Small,
            reduced_motion: false,
        };
        let res = resolve(theme, appearance, None);
        let page_default = if dark {
            Color32::from_rgb(34, 34, 38)
        } else {
            Color32::from_rgb(255, 252, 244)
        };
        Self {
            window: rgba(
                &res,
                "surface.background",
                if dark {
                    Color32::from_rgb(27, 27, 30)
                } else {
                    Color32::from_rgb(238, 238, 242)
                },
            ),
            panel: rgba(
                &res,
                "surface.panel",
                if dark {
                    Color32::from_rgb(36, 36, 40)
                } else {
                    Color32::from_rgb(244, 244, 247)
                },
            ),
            chrome: rgba(
                &res,
                "surface.chrome",
                if dark {
                    Color32::from_rgb(44, 44, 49)
                } else {
                    Color32::from_rgb(239, 239, 243)
                },
            ),
            page: page_default,
            page_edge: rgba(
                &res,
                "line.border",
                if dark {
                    Color32::from_rgb(70, 70, 78)
                } else {
                    Color32::from_rgb(210, 208, 200)
                },
            ),
            canvas: rgba(
                &res,
                "surface.canvas",
                if dark {
                    Color32::from_rgb(28, 28, 32)
                } else {
                    Color32::from_rgb(232, 232, 236)
                },
            ),
            sunken: rgba(
                &res,
                "surface.sunken",
                if dark {
                    Color32::from_rgb(30, 30, 34)
                } else {
                    Color32::from_rgb(230, 230, 235)
                },
            ),
            raised: rgba(
                &res,
                "surface.raised",
                if dark {
                    Color32::from_rgb(48, 48, 54)
                } else {
                    Color32::from_rgb(252, 252, 253)
                },
            ),
            text: rgba(
                &res,
                "text.normal",
                if dark {
                    Color32::from_rgb(238, 238, 242)
                } else {
                    Color32::from_rgb(24, 24, 28)
                },
            ),
            muted: rgba(
                &res,
                "text.muted",
                if dark {
                    Color32::from_rgb(180, 180, 190)
                } else {
                    Color32::from_rgb(88, 88, 98)
                },
            ),
            faint: rgba(
                &res,
                "text.faint",
                if dark {
                    Color32::from_rgb(138, 138, 150)
                } else {
                    Color32::from_rgb(130, 130, 142)
                },
            ),
            accent: rgba(&res, "accent.solid", Color32::from_rgb(53, 132, 228)),
            accent_soft: rgba(
                &res,
                "accent.soft",
                if dark {
                    Color32::from_rgb(44, 66, 94)
                } else {
                    Color32::from_rgb(222, 235, 252)
                },
            ),
            on_accent: rgba(&res, "text.on_accent", Color32::WHITE),
            line: rgba(
                &res,
                "line.divider",
                if dark {
                    Color32::from_rgb(62, 62, 70)
                } else {
                    Color32::from_rgb(216, 216, 222)
                },
            ),
            border: rgba(
                &res,
                "line.border",
                if dark {
                    Color32::from_rgb(78, 78, 88)
                } else {
                    Color32::from_rgb(196, 196, 204)
                },
            ),
            hover: rgba(
                &res,
                "state.hover",
                if dark {
                    Color32::from_rgb(58, 58, 66)
                } else {
                    Color32::from_rgb(228, 228, 234)
                },
            ),
            pressed: rgba(
                &res,
                "state.pressed",
                if dark {
                    Color32::from_rgb(72, 72, 82)
                } else {
                    Color32::from_rgb(214, 214, 222)
                },
            ),
            good: rgba(&res, "status.good.solid", Color32::from_rgb(46, 160, 90)),
            bad: rgba(&res, "status.bad.solid", Color32::from_rgb(220, 68, 68)),
            warn: rgba(&res, "status.warn.solid", Color32::from_rgb(200, 150, 30)),
            dark,
        }
    }

    fn fallback(dark: bool) -> Self {
        Self {
            window: if dark {
                Color32::from_rgb(27, 27, 30)
            } else {
                Color32::from_rgb(238, 238, 242)
            },
            panel: if dark {
                Color32::from_rgb(36, 36, 40)
            } else {
                Color32::from_rgb(244, 244, 247)
            },
            chrome: if dark {
                Color32::from_rgb(44, 44, 49)
            } else {
                Color32::from_rgb(239, 239, 243)
            },
            page: if dark {
                Color32::from_rgb(34, 34, 38)
            } else {
                Color32::from_rgb(255, 252, 244)
            },
            page_edge: if dark {
                Color32::from_rgb(70, 70, 78)
            } else {
                Color32::from_rgb(210, 208, 200)
            },
            canvas: if dark {
                Color32::from_rgb(28, 28, 32)
            } else {
                Color32::from_rgb(232, 232, 236)
            },
            sunken: if dark {
                Color32::from_rgb(30, 30, 34)
            } else {
                Color32::from_rgb(230, 230, 235)
            },
            raised: if dark {
                Color32::from_rgb(48, 48, 54)
            } else {
                Color32::from_rgb(252, 252, 253)
            },
            text: if dark {
                Color32::from_rgb(238, 238, 242)
            } else {
                Color32::from_rgb(24, 24, 28)
            },
            muted: if dark {
                Color32::from_rgb(180, 180, 190)
            } else {
                Color32::from_rgb(88, 88, 98)
            },
            faint: if dark {
                Color32::from_rgb(138, 138, 150)
            } else {
                Color32::from_rgb(130, 130, 142)
            },
            accent: Color32::from_rgb(53, 132, 228),
            accent_soft: if dark {
                Color32::from_rgb(44, 66, 94)
            } else {
                Color32::from_rgb(222, 235, 252)
            },
            on_accent: Color32::WHITE,
            line: if dark {
                Color32::from_rgb(62, 62, 70)
            } else {
                Color32::from_rgb(216, 216, 222)
            },
            border: if dark {
                Color32::from_rgb(78, 78, 88)
            } else {
                Color32::from_rgb(196, 196, 204)
            },
            hover: if dark {
                Color32::from_rgb(58, 58, 66)
            } else {
                Color32::from_rgb(228, 228, 234)
            },
            pressed: if dark {
                Color32::from_rgb(72, 72, 82)
            } else {
                Color32::from_rgb(214, 214, 222)
            },
            good: Color32::from_rgb(46, 160, 90),
            bad: Color32::from_rgb(220, 68, 68),
            warn: Color32::from_rgb(200, 150, 30),
            dark,
        }
    }
}

pub fn apply(ctx: &egui::Context, p: &Palette) {
    ctx.all_styles_mut(|style| {
        let v = &mut style.visuals;
        v.dark_mode = p.dark;
        v.panel_fill = p.panel;
        v.window_fill = p.raised;
        v.extreme_bg_color = p.page;
        v.faint_bg_color = p.chrome;
        v.code_bg_color = p.sunken;
        v.window_stroke = egui::Stroke::new(1.0, p.border);
        v.selection.bg_fill = p.accent;
        v.selection.stroke = egui::Stroke::new(1.0, p.on_accent);
        v.hyperlink_color = p.accent;
        v.override_text_color = Some(p.text);
        v.widgets.noninteractive.bg_fill = p.panel;
        v.widgets.noninteractive.weak_bg_fill = p.panel;
        v.widgets.noninteractive.bg_stroke = egui::Stroke::new(1.0, p.line);
        v.widgets.noninteractive.fg_stroke = egui::Stroke::new(1.0, p.text);
        v.widgets.inactive.bg_fill = p.raised;
        v.widgets.inactive.weak_bg_fill = p.raised;
        v.widgets.inactive.bg_stroke = egui::Stroke::new(1.0, p.border);
        v.widgets.inactive.fg_stroke = egui::Stroke::new(1.0, p.text);
        v.widgets.hovered.bg_fill = p.hover;
        v.widgets.hovered.weak_bg_fill = p.hover;
        v.widgets.hovered.bg_stroke = egui::Stroke::new(1.0, p.accent);
        v.widgets.hovered.fg_stroke = egui::Stroke::new(1.0, p.text);
        v.widgets.active.bg_fill = p.pressed;
        v.widgets.active.weak_bg_fill = p.pressed;
        v.widgets.active.bg_stroke = egui::Stroke::new(1.0, p.accent);
        v.widgets.active.fg_stroke = egui::Stroke::new(1.0, p.text);
        v.widgets.open.bg_fill = p.accent_soft;
        v.widgets.open.weak_bg_fill = p.accent_soft;
        v.widgets.open.fg_stroke = egui::Stroke::new(1.0, p.text);
        v.window_corner_radius = egui::CornerRadius::same(6);
        v.menu_corner_radius = egui::CornerRadius::same(4);
        style.spacing.item_spacing = egui::vec2(5.0, 3.0);
        style.spacing.button_padding = egui::vec2(6.0, 3.0);
        style.spacing.interact_size.y = 22.0;
        style
            .text_styles
            .insert(egui::TextStyle::Body, egui::FontId::proportional(13.0));
        style
            .text_styles
            .insert(egui::TextStyle::Button, egui::FontId::proportional(12.5));
        style
            .text_styles
            .insert(egui::TextStyle::Small, egui::FontId::proportional(11.0));
        style
            .text_styles
            .insert(egui::TextStyle::Monospace, egui::FontId::monospace(12.0));
    });
}
