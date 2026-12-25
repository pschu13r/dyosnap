//! Colours, fonts and the egui style of the new design, light and dark. All values come
//! from the design (translucent ones are mixed with the stage: egui has no backdrop blur).
//! Windows use them through `widgets`.

use super::*;
use egui::epaint::Shadow;
use egui::epaint::text::{FontTweak, VariationCoords};

pub(crate) const ACCENT: Color32 = Color32::from_rgb(47, 98, 228);

#[derive(Clone, Copy)]
pub(crate) struct Look {
    pub dark: bool,
    pub fg: Color32,
    pub dim: Color32,
    pub stage: Color32,
    /// Capsules and the tool pill (the design's glass over the stage).
    pub glass: Color32,
    /// Menus and popovers. They lie over the picture, and without a blur behind them
    /// anything see-through reads as dirt, so they are solid.
    pub pop: Color32,
    pub hair: Color32,
    pub hover: Color32,
    pub pressed: Color32,
    /// Hover background of a whole area, such as the open colour button.
    pub well: Color32,
    pub track: Color32,
    pub disabled: Color32,
    pub ok: Color32,
    /// Keyboard focus.
    pub ring: Color32,
    /// Thin line around capsules, outside and inside.
    pub edge_out: Color32,
    pub edge_in: Color32,
    pub drop: Color32,
    /// Around the chosen colour, between it and the blue ring.
    pub gap_ring: Color32,
    /// Background of the start window and Settings.
    pub window: Color32,
    /// Grouped rows and tiles on that background (see `widgets::raised`).
    pub card: Color32,
    /// Secondary text, stronger than `dim`.
    pub sub: Color32,
    pub link: Color32,
}

fn black(a: f32) -> Color32 {
    Color32::from_black_alpha((a * 255.0).round() as u8)
}

fn white(a: f32) -> Color32 {
    Color32::from_white_alpha((a * 255.0).round() as u8)
}

fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color32 {
    Color32::from_rgba_unmultiplied(r, g, b, (a * 255.0).round() as u8)
}

impl Look {
    pub fn new(dark: bool) -> Self {
        let rgb = Color32::from_rgb;
        if dark {
            Self {
                dark,
                fg: rgb(0xf2, 0xf3, 0xf5),
                dim: rgb(0xa6, 0xa9, 0xb0),
                stage: rgb(0x1a, 0x1b, 0x1f),
                glass: rgb(51, 52, 59),
                pop: rgb(54, 56, 63),
                hair: white(0.16),
                hover: white(0.10),
                pressed: white(0.18),
                well: white(0.11),
                track: white(0.26),
                disabled: white(0.30),
                ok: rgb(0x4f, 0xd0, 0x7a),
                ring: rgba(134, 164, 255, 0.75),
                edge_out: black(0.6),
                edge_in: white(0.15),
                drop: black(0.35),
                gap_ring: rgb(0x3a, 0x3c, 0x43),
                window: rgb(0x1a, 0x1b, 0x1f),
                card: rgb(0x2a, 0x2b, 0x30),
                sub: rgb(0xc6, 0xc8, 0xce),
                link: rgb(0x86, 0xa4, 0xff),
            }
        } else {
            Self {
                dark,
                fg: rgb(0x1d, 0x1f, 0x24),
                dim: rgb(0x5f, 0x63, 0x6b),
                stage: rgb(0xe9, 0xea, 0xed),
                glass: rgb(249, 249, 250),
                pop: rgb(250, 250, 251),
                hair: black(0.13),
                hover: black(0.06),
                pressed: black(0.13),
                well: black(0.07),
                track: black(0.2),
                disabled: black(0.28),
                ok: rgb(0x1d, 0x8a, 0x45),
                ring: rgba(47, 98, 228, 0.6),
                edge_out: black(0.12),
                edge_in: white(0.9),
                drop: rgba(20, 24, 40, 0.12),
                gap_ring: Color32::WHITE,
                window: rgb(0xf0, 0xf1, 0xf4),
                card: Color32::WHITE,
                sub: rgb(0x44, 0x48, 0x4f),
                link: rgb(0x25, 0x58, 0xd8),
            }
        }
    }

    /// The raised background of a capsule, button or the pill.
    pub fn capsule(&self, p: &egui::Painter, r: Rect, radius: f32) {
        let shadow = Shadow {
            offset: [0, 1],
            blur: 4,
            spread: 0,
            color: self.drop,
        };
        p.add(shadow.as_shape(r, radius));
        p.rect_filled(r, radius, self.glass);
        p.rect_stroke(
            r,
            radius,
            Stroke::new(0.5, self.edge_out),
            StrokeKind::Outside,
        );
        p.rect_stroke(
            r,
            radius,
            Stroke::new(0.5, self.edge_in),
            StrokeKind::Inside,
        );
    }

    /// The frame of a menu or popover.
    pub fn popup_frame(&self, radius: u8, margin: i8) -> Frame {
        Frame::new()
            .fill(self.pop)
            .inner_margin(Margin::same(margin))
            .corner_radius(radius)
            .stroke(Stroke::new(
                0.5,
                if self.dark { white(0.16) } else { black(0.14) },
            ))
            .shadow(Shadow {
                offset: [0, 12],
                blur: 36,
                spread: 0,
                color: black(0.3),
            })
    }

    /// The egui style while the editor draws: for tooltips, dialogs, the colour picker and
    /// the crop buttons. `base` is the app's own (dark) style.
    pub fn style(&self, base: &egui::Style) -> egui::Style {
        let mut s = base.clone();
        let mut v = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        let solid = self.pop;
        let button = if self.dark {
            Color32::from_rgb(78, 80, 88)
        } else {
            Color32::from_rgb(236, 237, 240)
        };
        let hovered = if self.dark {
            Color32::from_rgb(94, 96, 105)
        } else {
            Color32::from_rgb(222, 223, 228)
        };
        v.panel_fill = self.stage;
        v.window_fill = solid;
        v.window_stroke = Stroke::new(0.5, self.hair);
        v.extreme_bg_color = if self.dark {
            Color32::from_rgb(28, 29, 34)
        } else {
            Color32::WHITE
        };
        v.selection.bg_fill = ACCENT;
        v.selection.stroke = Stroke::new(1.0, Color32::WHITE);
        v.hyperlink_color = ACCENT;
        v.window_corner_radius = CornerRadius::same(14);
        v.menu_corner_radius = CornerRadius::same(10);
        for (w, fill) in [
            (&mut v.widgets.noninteractive, solid),
            (&mut v.widgets.inactive, button),
            (&mut v.widgets.hovered, hovered),
            (&mut v.widgets.active, hovered),
            (&mut v.widgets.open, hovered),
        ] {
            w.weak_bg_fill = fill;
            w.bg_fill = fill;
            w.fg_stroke.color = self.fg;
            w.corner_radius = CornerRadius::same(7);
        }
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, self.hair);
        v.widgets.inactive.bg_stroke = Stroke::new(0.5, self.hair);
        s.visuals = v;
        for f in s.text_styles.values_mut() {
            f.family = family(400);
        }
        s
    }
}

/// The font family of the design's weight `w` (400, 510, 600 or 650).
pub(crate) fn family(w: u16) -> egui::FontFamily {
    egui::FontFamily::Name(match w {
        510 => "ui510".into(),
        600 => "ui600".into(),
        650 => "ui650".into(),
        _ => "ui400".into(),
    })
}

pub(crate) fn font(size: f32, weight: u16) -> FontId {
    FontId::new(size, family(weight))
}

/// macOS: the system's variable UI font, read at run time (never shipped with DyoSnap).
#[cfg(not(target_os = "linux"))]
fn ui_font() -> Option<egui::epaint::text::Blob> {
    let bytes = std::fs::read(platform::UI_FONT?).ok()?;
    Some(Arc::new(bytes))
}

/// Linux has no UI font to count on: Inter is compiled in (SIL OFL 1.1, see linux/fonts).
#[cfg(target_os = "linux")]
fn ui_font() -> Option<egui::epaint::text::Blob> {
    Some(Arc::new(
        include_bytes!("../../linux/fonts/InterVariable.ttf").as_slice(),
    ))
}

/// Adds the families above: the variable UI font at each weight (see `ui_font`), with
/// egui's fonts behind it for key symbols and other scripts. Without that font the families
/// are egui's fonts alone.
pub(super) fn add_fonts(fonts: &mut egui::FontDefinitions) {
    let fallback = fonts
        .families
        .get(&egui::FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    let system = ui_font();
    for weight in [400u16, 510, 600, 650] {
        let mut list = fallback.clone();
        if let Some(bytes) = &system {
            let name = format!("system{weight}");
            // The optical size for small text, as AppKit picks it.
            let coords = VariationCoords::new([(b"wght", f32::from(weight)), (b"opsz", 17.0)]);
            let tweak = FontTweak {
                coords,
                hinting: Some(false),
                subpixel_binning: Some(true),
                ..Default::default()
            };
            fonts.font_data.insert(
                name.clone(),
                Arc::new(egui::FontData::from_blob(bytes.clone(), 0).tweak(tweak)),
            );
            list.insert(0, name);
        }
        fonts.families.insert(family(weight), list);
    }
}
