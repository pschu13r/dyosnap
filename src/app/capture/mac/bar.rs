//! The content of the recording bar, a window of its own (see `capture::rec_session`): dot and
//! time to drag it by, then Pause, Stop, Cancel and the button that collapses it to the dot
//! and time. Its size comes from `recbar`.

use super::*;
use crate::app::widgets::{self, Button, Glyph, Look, Tone, begin_style, end_style, font};

const RADIUS: f32 = 26.0;

const PAUSE: Glyph = Glyph::filled("M2.500 1h3v12h-3zM8.500 1h3v12h-3z", 14.0, 12.0);
const PLAY: Glyph = Glyph::filled("M3.500.800v12.400L13.500 7z", 14.0, 12.0);
const STOP: Glyph = Glyph::filled(
    "M2.500 0h5A2.500 2.500 0 0 1 10 2.500v5A2.500 2.500 0 0 1 7.500 10h-5A2.500 2.500 0 0 1 0 7.500v-5A2.500 2.500 0 0 1 2.500 0z",
    10.0,
    10.0,
);
const CANCEL: Glyph = Glyph::line("M2 2l8 8M10 2l-8 8", 12.0, 12.0, 2.0);
const COLLAPSE: Glyph = Glyph::line("M5 10h10", 20.0, 18.0, 1.9);

/// Makes the corners of the bar's window round.
pub(in crate::app::capture) fn round_bar(title: &str) {
    super::corners::round_window(title, f64::from(RADIUS));
}

/// The colour of the dot and of the frame around the area.
pub(in crate::app::capture) fn tone(paused: bool) -> Color32 {
    if paused { Color32::from_rgb(0xff, 0xaa, 0x00) } else { Color32::from_rgb(0xe8, 0x29, 0x1f) }
}

pub(in crate::app::capture) struct Bar<'a> {
    pub elapsed: &'a str,
    pub paused: bool,
    pub can_pause: bool,
    pub collapsed: bool,
}

/// Fills the window of `ui`. Returns what was clicked, and whether the bar is to collapse or
/// expand.
pub(in crate::app::capture) fn bar(ui: &mut Ui, b: &Bar) -> (Option<Action>, bool) {
    let ctx = ui.ctx().clone();
    let look = begin_style(ui, true);
    let r = ui.max_rect();
    let painter = ui.painter().clone();
    glass(&painter, r, RADIUS, false);
    let number = font(16.0, 600);
    let time_w = digits_width(&painter, b.elapsed, &number);
    let mut act = None;
    let mut toggle = false;

    // Dot and time: the grip. Collapsed it is the whole bar, and a click expands it.
    let grip = match b.collapsed {
        true => r,
        false => Rect::from_min_size(pos2(r.min.x + 10.0, r.center().y - 18.0), vec2(4.0 + 24.0 + 10.0 + time_w + 10.0, 36.0)),
    };
    let sense = if b.collapsed { Sense::click_and_drag() } else { Sense::CLICK | Sense::DRAG };
    let resp = ui.interact(grip, Id::new(if b.collapsed { "recbar_pill" } else { "recbar_grip" }), sense);
    // Dragging the window is left to the system; it starts on the first movement.
    if resp.drag_started() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if resp.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::Grab);
    }
    if b.collapsed {
        widgets::feedback(&painter, &look, r, RADIUS, &resp);
        widgets::focus_ring(&painter, &look, r.shrink(5.0), RADIUS - 5.0, &resp);
    }
    let dot = pos2(r.min.x + 10.0 + 4.0 + 12.0, r.center().y);
    let color = tone(b.paused);
    painter.circle_filled(dot, 12.0, color);
    painter.circle_filled(dot, 10.0, white(0.95));
    painter.circle_filled(dot, 8.5, color);
    digits(&painter, pos2(dot.x + 12.0 + 10.0, r.center().y), b.elapsed, &number, Color32::WHITE);

    if b.collapsed {
        if resp.on_hover_text("Show the controls").clicked() {
            toggle = true;
        }
        end_style(&ctx);
        return (act, toggle);
    }

    // From the right.
    let mut right = r.max.x - 8.0;
    let mut slot = |w: f32| {
        let at = Rect::from_min_size(pos2(right - w, r.center().y - 18.0), vec2(w, 36.0));
        right = at.min.x - 8.0;
        at
    };
    let collapse = slot(30.0);
    let cancel = slot(96.0);
    let stop = slot(96.0);
    let pause = b.can_pause.then(|| slot(96.0));

    // In the order of the Tab key: from the left.
    if let Some(at) = pause {
        let (text, icon) = if b.paused { ("Resume", &PLAY) } else { ("Pause", &PAUSE) };
        // One id for both, so the keyboard stays on the button.
        if button(ui, &look, "recbar_pause", at, Tone::Soft, icon, text) {
            act = Some(Action::PauseRec);
        }
    }
    if button(ui, &look, "recbar_stop", stop, Tone::Red, &STOP, "Stop") {
        act = Some(Action::FinishRec);
    }
    if button(ui, &look, "recbar_cancel", cancel, Tone::Soft, &CANCEL, "Cancel") {
        act = Some(Action::CancelRec);
    }
    let resp = widgets::control(ui, Id::new("recbar_collapse"), collapse, true);
    widgets::feedback(&painter, &look, collapse, 8.0, &resp);
    widgets::focus_ring(&painter, &look, collapse, 8.0, &resp);
    widgets::paint_icon(&painter, collapse.center(), &COLLAPSE, Color32::from_rgb(0xdf, 0xe1, 0xe7));
    if resp.on_hover_text("Collapse").clicked() {
        toggle = true;
    }
    end_style(&ctx);
    (act, toggle)
}

fn button(ui: &mut Ui, look: &Look, id: &str, at: Rect, tone: Tone, icon: &Glyph, text: &str) -> bool {
    Button::new(text).tone(tone).icon(icon).id(Id::new(id)).at(ui, look, at).clicked()
}
