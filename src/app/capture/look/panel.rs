//! The panel in the middle of the area before a recording: "Record", what will be recorded,
//! and behind that the options.

use super::*;
use crate::app::widgets::{self, Button, Glyph, Look, Tone, font};

/// Wide enough that what the options button says is not cut off.
const WIDTH: f32 = 336.0;
/// The line with the two buttons; also the panel's height while the options are closed.
const ROW_H: f32 = 52.0;
/// Wayland tells no app about clicks in other apps' windows: Linux has no switch for them.
const CLICKS: bool = !cfg!(target_os = "linux");
/// What the options add below it, and the note under them (see `note`).
const OPTIONS_H: f32 = if CLICKS { 194.0 } else { 160.0 };
const NOTE_H: f32 = 34.0;
const RADIUS: f32 = 26.0;
/// How far from a handle of the area a drag still takes it (see `edges_near`).
const GRAB: f32 = 8.0;
/// Distance to the area where the panel goes below or above it.
pub(super) const APART: f32 = 12.0;

const DOT: Glyph = Glyph::filled("M0 5a5 5 0 1 0 10 0a5 5 0 1 0-10 0z", 10.0, 10.0);
const DOWN: Glyph = Glyph::line("M2.500 4.500 6 8l3.500-3.500", 12.0, 12.0, 1.6);
const UP: Glyph = Glyph::line("M2.500 7.500 6 4l3.500 3.500", 12.0, 12.0, 1.6);
/// The two chevrons behind a value (the design's 10 x 12 view box, centred in a square).
const UP_DOWN: Glyph = Glyph::line(
    "M3.500 4.500 6 2l2.500 2.500M3.500 7.500 6 10l2.500-2.500",
    12.0,
    10.8,
    1.6,
);

const NO_AUDIO: &str = "Do Not Record Audio";

pub(super) struct Panel<'a> {
    pub si: usize,
    /// Where it goes (see `place`).
    pub rect: Rect,
    pub open: &'a mut bool,
    pub settings: &'a mut Settings,
    pub devices: &'a Arc<Mutex<Option<Devices>>>,
    pub has_ff: bool,
    /// Whether a change is written to the settings file.
    pub save: bool,
}

/// What is said under the options, if anything.
fn note(has_ff: bool) -> Option<&'static str> {
    if !has_ff {
        return Some("Install ffmpeg for frame rate, quality, pause and trimming.");
    }
    // Linux: the system's ffmpeg may lack the usual encoder.
    #[cfg(target_os = "linux")]
    return crate::platform::encoder_note();
    #[cfg(not(target_os = "linux"))]
    None
}

pub(super) fn height(open: bool, has_ff: bool) -> f32 {
    match (open, note(has_ff)) {
        (false, _) => ROW_H,
        (true, None) => ROW_H + OPTIONS_H,
        (true, Some(_)) => ROW_H + OPTIONS_H + NOTE_H,
    }
}

/// Where the panel is relative to the area.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Side {
    Over,
    Below,
    Above,
    Right,
    Left,
}

/// Whether `r` covers where one of the area's eight handles is grabbed.
pub(super) fn covers_handle(r: Rect, area: Rect) -> bool {
    let grab = |c: Pos2| Rect::from_center_size(c, Vec2::splat(2.0 * GRAB));
    super::overlay::handle_points(area)
        .into_iter()
        .any(|c| r.intersect(grab(c)).is_positive())
}

/// Over the area, unless the closed panel would cover a handle there: then below it, above it,
/// right or left of it, where the screen has room. The options do not change the side.
fn side(area: Rect, full: Rect) -> Side {
    if !covers_handle(at(area, full, ROW_H, Side::Over), area) {
        Side::Over
    } else if area.max.y + APART + ROW_H <= full.max.y - 4.0 {
        Side::Below
    } else if area.min.y - APART - ROW_H >= full.min.y + 4.0 {
        Side::Above
    } else if area.max.x + APART + WIDTH <= full.max.x - 4.0 {
        Side::Right
    } else if area.min.x - APART - WIDTH >= full.min.x + 4.0 {
        Side::Left
    } else {
        Side::Over
    }
}

/// Where the panel goes (see `side`). Over the area it is centred, with the line of buttons in
/// its middle. It is moved up or aside where it would leave the screen.
pub(super) fn place(area: Rect, full: Rect, height: f32) -> Rect {
    at(area, full, height, side(area, full))
}

fn at(area: Rect, full: Rect, height: f32, side: Side) -> Rect {
    let keep = |v: f32, min: f32, max: f32| v.min(max).max(min);
    let x = match side {
        Side::Right => area.max.x + APART,
        Side::Left => area.min.x - APART - WIDTH,
        _ => area.center().x - WIDTH / 2.0,
    };
    let x = keep(x, full.min.x + 4.0, full.max.x - 4.0 - WIDTH);
    let y = match side {
        Side::Over | Side::Right | Side::Left => area.center().y - ROW_H / 2.0,
        Side::Below => area.max.y + APART,
        Side::Above => area.min.y - APART - height,
    };
    let y = keep(y, full.min.y + 4.0, full.max.y - 4.0 - height);
    Rect::from_min_size(pos2(x, y), vec2(WIDTH, height))
}

/// Draws the panel; true when "Record" was clicked.
pub(super) fn show(ui: &mut Ui, look: &Look, p: Panel) -> bool {
    let Panel {
        si,
        rect,
        open,
        settings,
        devices,
        has_ff,
        save,
    } = p;
    let painter = ui.painter().clone();
    // It takes every click and drag on it: none of them reaches the area below. Not for the
    // keyboard.
    ui.interact(rect, Id::new(("rec_panel", si)), Sense::CLICK | Sense::DRAG);
    let open_rows = rect.height() > ROW_H;
    surface(
        &painter,
        rect,
        RADIUS,
        true,
        if open_rows { SOLID } else { GLASS },
    );

    let label = painter.layout_no_wrap("Record".into(), font(13.0, 600), Color32::WHITE);
    let record = Rect::from_min_size(
        rect.min + vec2(8.0, 8.0),
        vec2((12.0 + 10.0 + 8.0 + label.size().x + 16.0).round(), 36.0),
    );
    let record_resp = Button::new("")
        .tone(Tone::Red)
        .id(Id::new(("rec_btn", si)))
        .at(ui, look, record);
    widgets::paint_icon(
        &painter,
        pos2(record.min.x + 17.0, record.center().y),
        &DOT,
        Color32::WHITE,
    );
    painter.galley(
        pos2(
            record.min.x + 30.0,
            record.center().y - label.size().y / 2.0,
        ),
        label,
        Color32::WHITE,
    );
    let record_clicked = record_resp.on_hover_text("Record (Enter)").clicked();

    let options = Rect::from_min_max(
        pos2(record.max.x + 6.0, record.min.y),
        pos2(rect.max.x - 8.0, record.max.y),
    );
    let resp = widgets::control(ui, Id::new(("options_btn", si)), options, true);
    painter.rect_filled(options, 18.0, white(if *open { 0.24 } else { 0.12 }));
    widgets::feedback(&painter, look, options, 18.0, &resp);
    widgets::focus_ring(&painter, look, options, 18.0, &resp);
    let audio = settings.audio.as_deref().unwrap_or("No audio");
    // "Low (half size)" is just "Low" here.
    let quality = settings
        .quality
        .short_label()
        .split(' ')
        .next()
        .unwrap_or_default();
    let summary = format!("{} fps · {quality} · {audio}", settings.fps);
    let small = font(12.0, 400);
    let summary = elided(
        &painter,
        &summary,
        &small,
        options.width() - 12.0 - 6.0 - 12.0 - 10.0,
    );
    painter.text(
        pos2(options.min.x + 12.0, options.center().y),
        Align2::LEFT_CENTER,
        summary,
        small,
        Color32::WHITE,
    );
    let chevron = pos2(options.max.x - 16.0, options.center().y);
    widgets::paint_icon(
        &painter,
        chevron,
        if *open { &UP } else { &DOWN },
        Color32::WHITE,
    );
    if resp.on_hover_text("Recording options").clicked() {
        *open = !*open;
    }

    if open_rows {
        // The menus of the rows have the panel's colour.
        let look = Look {
            pop: SOLID,
            ..*look
        };
        rows(ui, &look, si, rect, settings, devices, has_ff, save);
    }
    record_clicked
}

#[allow(clippy::too_many_arguments)]
fn rows(
    ui: &mut Ui,
    look: &Look,
    si: usize,
    panel: Rect,
    s: &mut Settings,
    devices: &Arc<Mutex<Option<Devices>>>,
    has_ff: bool,
    save: bool,
) {
    let mut changed = false;
    let (left, right) = (panel.min.x + 18.0, panel.max.x - 18.0);
    let painter = ui.painter().clone();
    let mut y = panel.min.y + ROW_H;
    let line = |y: f32| {
        painter.rect_filled(
            Rect::from_min_max(pos2(left, y), pos2(right, y + 1.0)),
            0.0,
            white(0.14),
        )
    };
    let name = |y: f32, text: &str| {
        painter.text(
            pos2(left, y + 17.0),
            Align2::LEFT_CENTER,
            text,
            font(13.0, 400),
            Color32::from_rgb(0xdf, 0xe1, 0xe7),
        );
    };
    line(y);
    y += 5.0;

    name(y, "Frame rate");
    let fps_name = |f| format!("{f} frames per second");
    let fps = [10, 15, 24, 30, 60].map(|f| (f, fps_name(f)));
    let saved = fps_name(s.fps);
    changed |= choice(
        ui,
        look,
        ("fps", si),
        y,
        right,
        &fps,
        &mut s.fps,
        saved,
        has_ff,
    );
    y += 34.0;

    name(y, "Quality");
    let qualities =
        [Quality::High, Quality::Medium, Quality::Low].map(|q| (q, q.short_label().to_string()));
    let saved = s.quality.short_label().to_string();
    changed |= choice(
        ui,
        look,
        ("quality", si),
        y,
        right,
        &qualities,
        &mut s.quality,
        saved,
        has_ff,
    );
    y += 34.0;

    name(y, "Audio input");
    let mut inputs = vec![(None, NO_AUDIO.to_string())];
    if has_ff {
        let names = devices
            .lock()
            .ok()
            .and_then(|d| d.as_ref().map(|d| d.audio_inputs.clone()))
            .unwrap_or_default();
        inputs.extend(names.into_iter().map(|n| (Some(n.clone()), n)));
    } else {
        inputs.push((
            Some("Default".to_string()),
            "Default microphone".to_string(),
        ));
    }
    let saved = s.audio.clone().unwrap_or_else(|| NO_AUDIO.to_string());
    changed |= choice(
        ui,
        look,
        ("audio", si),
        y,
        right,
        &inputs,
        &mut s.audio,
        saved,
        true,
    );
    y += 34.0 + 4.0;

    line(y);
    y += 5.0;
    let switches = [
        ("Capture mouse cursor", &mut s.capture_cursor),
        ("Capture mouse clicks", &mut s.capture_clicks),
    ];
    for (text, on) in switches.into_iter().take(if CLICKS { 2 } else { 1 }) {
        name(y, text);
        let at = Rect::from_min_size(pos2(right - 38.0, y + 6.0), vec2(38.0, 22.0));
        let builder = egui::UiBuilder::new()
            .id_salt(("rec_switch", si, text))
            .max_rect(at);
        changed |= ui
            .scope_builder(builder, |ui| widgets::switch(ui, look, on))
            .inner
            .changed();
        y += 34.0;
    }

    if let Some(note) = note(has_ff) {
        let galley = painter.layout(note.into(), font(11.0, 400), look.dim, right - left);
        painter.galley(pos2(left, y + 2.0), galley, look.dim);
    }
    if changed && save {
        s.save();
    }
}

/// The value at the right of a row, with a menu of `choices`; true when another was chosen.
/// `label` of the row is at the left, so a long value (a device) is cut short. `saved` names a
/// value that is not among the choices.
#[allow(clippy::too_many_arguments)]
fn choice<T: Clone + PartialEq>(
    ui: &mut Ui,
    look: &Look,
    id: (&str, usize),
    y: f32,
    right: f32,
    choices: &[(T, String)],
    value: &mut T,
    saved: String,
    enabled: bool,
) -> bool {
    let painter = ui.painter().clone();
    let strong = font(13.0, 510);
    // A device that is gone is still the setting: it shows its name.
    let shown = choices
        .iter()
        .find(|(v, _)| v == value)
        .map(|(_, t)| t.clone());
    let shown = shown.unwrap_or(saved);
    let text = elided(&painter, &shown, &strong, 150.0);
    let galley = painter.layout_no_wrap(text, strong.clone(), Color32::WHITE);
    let width = galley.size().x + 7.0 + 9.0;
    let r = Rect::from_min_size(pos2(right - width, y), vec2(width, 34.0));
    let resp = widgets::control(ui, Id::new(("rec_value", id)), r, enabled);
    if enabled {
        widgets::feedback(&painter, look, r.expand2(vec2(6.0, 0.0)), 8.0, &resp);
        widgets::focus_ring(&painter, look, r.expand2(vec2(6.0, 0.0)), 8.0, &resp);
    }
    let color = if enabled {
        Color32::WHITE
    } else {
        look.disabled
    };
    painter.galley_with_override_text_color(
        pos2(r.min.x, r.center().y - galley.size().y / 2.0),
        galley,
        color,
    );
    let chevrons = if enabled { white(0.7) } else { look.disabled };
    widgets::paint_icon(
        &painter,
        pos2(r.max.x - 4.5, r.center().y),
        &UP_DOWN,
        chevrons,
    );

    let mut changed = false;
    let normal = font(13.0, 400);
    // Room for the label, the margins and the check mark.
    let widest = choices
        .iter()
        .map(|(_, t)| widgets::text_width(&painter, t, normal.clone()))
        .fold(0.0, f32::max);
    let menu_width = (widest + 48.0).clamp(120.0, 320.0);
    widgets::menu(
        look,
        &resp,
        r,
        egui::RectAlign::BOTTOM_END,
        menu_width,
        |ui| {
            for (v, t) in choices {
                let t = elided(ui.painter(), t, &normal, menu_width - 48.0);
                if widgets::check_row(ui, look, &t, v == value) {
                    // A click closes the menu by itself, a pick with the keyboard does not.
                    ui.close();
                    if v != value {
                        *value = v.clone();
                        changed = true;
                    }
                }
            }
        },
    );
    changed
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_panel_stays_on_the_screen() {
        let full = Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0));
        let area = Rect::from_min_size(pos2(99.0, 65.0), vec2(1243.0, 770.0));
        let closed = place(area, full, height(false, true));
        assert_eq!(closed.center(), area.center());
        // A small area in the bottom left corner, the options open.
        let corner = Rect::from_min_size(pos2(0.0, 860.0), vec2(40.0, 40.0));
        for has_ff in [true, false] {
            assert!(full.contains_rect(place(corner, full, height(true, has_ff))));
        }
    }

    #[test]
    fn the_summary_is_not_cut_off() {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        crate::app::editor_style::add_fonts(&mut fonts);
        ctx.set_fonts(fonts);
        let devices = Arc::new(Mutex::new(None));
        for fps in [10, 15, 24, 30, 60] {
            for quality in [Quality::High, Quality::Medium, Quality::Low] {
                for audio in [
                    None,
                    Some("Default"),
                    Some("Microphone"),
                    Some("System audio"),
                ] {
                    let mut settings = Settings {
                        fps,
                        quality,
                        audio: audio.map(String::from),
                        ..Settings::default()
                    };
                    let mut open = false;
                    let output = ctx.run_ui(Default::default(), |ui| {
                        let look = widgets::begin_style(ui, true);
                        let rect = Rect::from_min_size(pos2(100.0, 100.0), vec2(WIDTH, ROW_H));
                        let panel = Panel {
                            si: 0,
                            rect,
                            open: &mut open,
                            settings: &mut settings,
                            devices: &devices,
                            has_ff: true,
                            save: false,
                        };
                        show(ui, &look, panel);
                        widgets::end_style(ui.ctx());
                    });
                    let quality = quality.short_label().split(' ').next().unwrap_or_default();
                    let summary =
                        format!("{fps} fps · {quality} · {}", audio.unwrap_or("No audio"));
                    let whole = output.shapes.iter().any(
                        |s| matches!(&s.shape, egui::Shape::Text(t) if t.galley.text() == summary),
                    );
                    output.drop_without_applying_deltas();
                    assert!(whole, "{summary}");
                }
            }
        }
    }

    #[test]
    fn the_panel_leaves_the_handles_of_a_small_area_free() {
        let full = Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0));
        let area = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
        // Wide and high enough: it stays over the area.
        assert_eq!(
            side(area(500.0, 300.0, WIDTH + 16.0, 68.0), full),
            Side::Over
        );
        // Too low or too narrow: below.
        for a in [
            area(500.0, 300.0, 600.0, 60.0),
            area(500.0, 300.0, 300.0, 300.0),
            area(500.0, 300.0, 40.0, 40.0),
        ] {
            for h in [height(false, true), height(true, true)] {
                let p = place(a, full, h);
                assert_eq!(
                    (side(a, full), p.min.y),
                    (Side::Below, a.max.y + 12.0),
                    "{a:?}"
                );
                assert!(!covers_handle(p, a));
            }
        }
        // No room below: above, and the options grow upwards.
        let low = area(500.0, 800.0, 200.0, 80.0);
        for h in [height(false, true), height(true, true)] {
            assert_eq!(place(low, full, h).max.y, 800.0 - 12.0);
        }
        // Room below for the closed panel only: the options do not send it above.
        let near = area(500.0, 700.0, 200.0, 100.0);
        assert_eq!(place(near, full, height(false, true)).min.y, 812.0);
        assert_eq!(place(near, full, height(true, true)).max.y, 896.0);
        // Neither: beside it, right where there is room, else left.
        for (x, at) in [(500.0, Side::Right), (1200.0, Side::Left)] {
            let tall = area(x, 20.0, 200.0, 860.0);
            assert_eq!(side(tall, full), at);
            let p = place(tall, full, height(false, true));
            assert!(!covers_handle(p, tall));
            assert_eq!(p.center().y, tall.center().y);
        }
    }
}
