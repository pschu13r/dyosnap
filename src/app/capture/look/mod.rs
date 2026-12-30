//! The new look of the capture overlay, on both systems: the overlay itself (`overlay`), the
//! record panel (`panel`) and on Linux the countdown (`countdown`). Always dark. The
//! recording bar with the same look is the Mac's own (see `capture::mac`).
//!
//! This file has what they share.

use super::*;
use crate::app::widgets::font;
use egui::epaint::Shadow;

#[cfg(target_os = "linux")]
mod countdown;
mod overlay;
mod panel;

#[cfg(target_os = "linux")]
pub(super) use countdown::countdown;
pub(super) use overlay::{Overlay, overlay};

/// Capsules and the panel lie over the picture and there is no blur, so they are nearly
/// solid: rgb(38, 40, 48) at 0.92.
const GLASS: Color32 = Color32::from_rgba_premultiplied(35, 37, 44, 235);

/// The same colour without the see-through: the panel with its options open and their menus,
/// where the picture's text would mix with the rows.
const SOLID: Color32 = Color32::from_rgb(38, 40, 48);

fn white(a: f32) -> Color32 {
    Color32::from_white_alpha((a * 255.0).round() as u8)
}

fn black(a: f32) -> Color32 {
    Color32::from_black_alpha((a * 255.0).round() as u8)
}

/// The colour of a running recording, or of a paused one: the dot in the Mac's bar and the
/// frame around the area.
pub(super) fn tone(paused: bool) -> Color32 {
    if paused {
        Color32::from_rgb(0xff, 0xaa, 0x00)
    } else {
        Color32::from_rgb(0xe8, 0x29, 0x1f)
    }
}

/// The soft shadow under a shape `r`, `down` points lower. egui draws stray lines around a
/// blur close to the shape's height, so a low shape gets a narrower one.
fn drop_shadow(p: &egui::Painter, r: Rect, radius: f32, down: i8, blur: u8, color: Color32) {
    let blur = f32::from(blur).min(r.size().min_elem() * 0.75) as u8;
    let shadow = Shadow {
        offset: [0, down],
        blur,
        spread: 0,
        color,
    };
    p.add(shadow.as_shape(r, radius));
}

/// The background of a capsule, the panel or the bar. `shadow`: not in a window of its own,
/// which would cut it off.
pub(super) fn glass(p: &egui::Painter, r: Rect, radius: f32, shadow: bool) {
    surface(p, r, radius, shadow, GLASS);
}

/// `glass` with another background.
fn surface(p: &egui::Painter, r: Rect, radius: f32, shadow: bool, fill: Color32) {
    if shadow {
        drop_shadow(p, r, radius, 12, 36, black(0.35));
    }
    p.rect_filled(r, radius, fill);
    p.rect_stroke(r, radius, Stroke::new(0.5, white(0.18)), StrokeKind::Inside);
    // The light line inside the upper edge.
    let top = Rect::from_min_size(r.min, vec2(r.width(), radius.min(r.height() / 2.0) / 2.0));
    p.with_clip_rect(top)
        .rect_stroke(r, radius, Stroke::new(1.0, white(0.22)), StrokeKind::Inside);
    let kind = if shadow {
        StrokeKind::Outside
    } else {
        StrokeKind::Inside
    };
    p.rect_stroke(r, radius, Stroke::new(0.5, black(0.5)), kind);
}

/// The width of every digit of `font`: that of the widest one.
fn digit_width(p: &egui::Painter, font: &FontId) -> f32 {
    ('0'..='9')
        .map(|c| {
            p.layout_no_wrap(c.to_string(), font.clone(), Color32::WHITE)
                .size()
                .x
        })
        .fold(0.0, f32::max)
}

/// The width of `text` as `digits` draws it.
fn digits_width(p: &egui::Painter, text: &str, font: &FontId) -> f32 {
    let digit = digit_width(p, font);
    text.chars()
        .map(|c| match c.is_ascii_digit() {
            true => digit,
            false => {
                p.layout_no_wrap(c.to_string(), font.clone(), Color32::WHITE)
                    .size()
                    .x
            }
        })
        .sum()
}

/// Draws `text` with every digit equally wide, so numbers do not jitter (the design's tabular
/// figures: the system font's digits differ in width, and egui cannot ask for the others).
/// The left middle is at `at`; returns the right edge.
pub(super) fn digits(
    p: &egui::Painter,
    at: Pos2,
    text: &str,
    font: &FontId,
    color: Color32,
) -> f32 {
    let digit = digit_width(p, font);
    let mut x = at.x;
    for c in text.chars() {
        let w = match c.is_ascii_digit() {
            true => digit,
            false => {
                p.layout_no_wrap(c.to_string(), font.clone(), color)
                    .size()
                    .x
            }
        };
        p.text(
            pos2(x + w / 2.0, at.y),
            Align2::CENTER_CENTER,
            c,
            font.clone(),
            color,
        );
        x += w;
    }
    x
}

const HINT_HEIGHT: f32 = 40.0;
/// How far below the top of a screen the hint goes, when not at the bottom: on the Mac below
/// the menu bar and the notch.
const HINT_TOP: f32 = if cfg!(target_os = "macos") {
    48.0
} else {
    10.0
};

/// The area shown on a screen, and whether it has handles.
type Frame = Option<(Rect, bool)>;

/// Where the hint of `width` goes: `bottom` above the lower edge of the screen. Where it would
/// lie across the edge of `frame` or over one of its handles there, it goes to the top, unless
/// it would do the same there or lie on one of `others`. Then it stays at the bottom, and the
/// caller draws it below the frame.
fn hint_rect(full: Rect, width: f32, bottom: f32, frame: Frame, others: &[Rect]) -> Rect {
    let at = |y| {
        Rect::from_min_size(
            pos2(full.center().x - width / 2.0, y),
            vec2(width, HINT_HEIGHT),
        )
    };
    let covers = |r: Rect| {
        frame.is_some_and(|(f, handles)| {
            // Partly in the area and partly outside, or around all of it.
            let edge = r.intersects(f.expand(2.0)) && !f.shrink(2.0).contains_rect(r);
            edge || handles && panel::covers_handle(r, f)
        })
    };
    let low = at(full.max.y - bottom - HINT_HEIGHT);
    let high = at(full.min.y + HINT_TOP);
    if covers(low) && !covers(high) && !others.iter().any(|o| o.intersects(high)) {
        high
    } else {
        low
    }
}

/// Between the parts of the hint.
const HINT_GAP: f32 = 18.0;

/// The parts of the hint laid out, the first strong, and how wide the pill with them is.
fn hint_text(p: &egui::Painter, parts: &[&str], dim: Color32) -> (Vec<Arc<egui::Galley>>, f32) {
    let galleys: Vec<_> = parts
        .iter()
        .enumerate()
        .map(|(i, t)| {
            let (weight, color) = if i == 0 {
                (600, Color32::WHITE)
            } else {
                (400, dim)
            };
            p.layout_no_wrap((*t).into(), font(13.0, weight), color)
        })
        .collect();
    let width = galleys.iter().map(|g| g.size().x).sum::<f32>()
        + HINT_GAP * galleys.len().saturating_sub(1) as f32
        + 40.0;
    (galleys, width)
}

/// The pill at the bottom of a screen: what can be done now, the first part strong. It keeps
/// clear of `frame` and `others` (see `hint_rect`).
fn hint(
    p: &egui::Painter,
    full: Rect,
    bottom: f32,
    parts: &[&str],
    dim: Color32,
    frame: Frame,
    others: &[Rect],
) {
    let (galleys, width) = hint_text(p, parts, dim);
    let r = hint_rect(full, width, bottom, frame, others);
    glass(p, r, 20.0, true);
    let mut x = r.min.x + 20.0;
    for g in galleys {
        let w = g.size().x;
        p.galley(pos2(x, r.center().y - g.size().y / 2.0), g, dim);
        x += w + HINT_GAP;
    }
}

/// `text` cut to `width` with an ellipsis.
fn elided(p: &egui::Painter, text: &str, font: &FontId, width: f32) -> String {
    let fits = |s: &str| {
        p.layout_no_wrap(s.to_string(), font.clone(), Color32::WHITE)
            .size()
            .x
            <= width
    };
    if fits(text) {
        return text.to_string();
    }
    let mut cut = text.to_string();
    while cut.pop().is_some() {
        let s = format!("{}…", cut.trim_end());
        if fits(&s) {
            return s;
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Rect {
        Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1200.0))
    }

    fn area(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
        Rect::from_min_max(pos2(x0, y0), pos2(x1, y1))
    }

    /// The top edge of a hint 600 wide, 10 above the bottom: 1150 there.
    fn top(frame: Rect, handles: bool, others: &[Rect]) -> f32 {
        hint_rect(screen(), 600.0, 10.0, Some((frame, handles)), others)
            .min
            .y
    }

    #[test]
    fn the_hint_stays_at_the_bottom_where_it_is_free() {
        assert_eq!(hint_rect(screen(), 600.0, 10.0, None, &[]).min.y, 1150.0);
        // Above it, and all around it without a handle near.
        assert_eq!(top(area(240.0, 150.0, 1680.0, 1050.0), true, &[]), 1150.0);
        assert_eq!(top(screen(), true, &[]), 1150.0);
    }

    #[test]
    fn it_goes_to_the_top_where_it_would_cover_the_frame_or_a_handle() {
        // Areas near the bottom: a handle at the right, at the left, in the middle.
        for frame in [
            area(500.0, 1060.0, 800.0, 1170.0),
            area(1120.0, 1060.0, 1420.0, 1170.0),
            area(760.0, 1000.0, 1160.0, 1170.0),
            // Smaller than the hint and under it.
            area(900.0, 1160.0, 940.0, 1180.0),
        ] {
            assert_eq!(top(frame, true, &[]), HINT_TOP, "{frame:?}");
        }
        // Inside the area, but on the handle in the middle of its lower edge.
        let low = area(100.0, 500.0, 1800.0, 1194.0);
        assert_eq!(top(low, true, &[]), HINT_TOP);
        // A screenshot's area has no handles.
        assert_eq!(top(area(100.0, 500.0, 1800.0, 1194.0), false, &[]), 1150.0);
    }

    #[test]
    fn it_stays_at_the_bottom_where_the_top_is_taken_too() {
        // The area reaches both.
        assert_eq!(top(area(500.0, 40.0, 800.0, 1170.0), true, &[]), 1150.0);
        // The panel or the size pill is at the top.
        let low = area(500.0, 1060.0, 800.0, 1170.0);
        assert_eq!(top(low, true, &[area(800.0, 30.0, 1100.0, 92.0)]), 1150.0);
        assert_eq!(
            top(low, true, &[area(800.0, 900.0, 1100.0, 952.0)]),
            HINT_TOP
        );
    }
}
