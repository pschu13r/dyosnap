//! The content of the recording bar, a pill in a window of its own (see `capture::rec_session`):
//! dot and time, then Pause, Stop and Cancel as round icon buttons. Its size comes from
//! `recbar`. All but the buttons drags the window.

use super::*;
use crate::app::widgets::{Button, Glyph, Tone, begin_style, end_style, font};

const RADIUS: f32 = recbar::BAR_H / 2.0;
/// Side of a button, and the space between two.
const BUTTON: f32 = 32.0;
const BUTTON_GAP: f32 = 4.0;
/// Left of the dot, right of the last button, and between dot and time.
const PAD_LEFT: f32 = 14.0;
const PAD_RIGHT: f32 = 6.0;
const DOT: f32 = 8.0;
const DOT_GAP: f32 = 6.0;

const PAUSE: Glyph = Glyph::filled("M2.500 1h3v12h-3zM8.500 1h3v12h-3z", 14.0, 12.0);
const PLAY: Glyph = Glyph::filled("M3.500.800v12.400L13.500 7z", 14.0, 12.0);
const STOP: Glyph = Glyph::filled(
    "M2.500 0h5A2.500 2.500 0 0 1 10 2.500v5A2.500 2.500 0 0 1 7.500 10h-5A2.500 2.500 0 0 1 0 7.500v-5A2.500 2.500 0 0 1 2.500 0z",
    10.0,
    10.0,
);
const CANCEL: Glyph = Glyph::line("M2 2l8 8M10 2l-8 8", 12.0, 12.0, 1.8);

/// Makes the corners of the bar's window round, and gives it the tooltips `bar` returned.
/// They are the system's: egui's own would have no room in a window this small.
pub(in crate::app::capture) fn finish_bar_window(title: &str, tips: &[Tip]) {
    super::corners::round_window(title, f64::from(RADIUS));
    super::corners::window_tips(title, tips);
}

/// The tooltip of a button: where it is, and its text.
pub(in crate::app::capture) type Tip = (Rect, String);

pub(in crate::app::capture) struct Bar<'a> {
    pub elapsed: &'a str,
    pub paused: bool,
    pub can_pause: bool,
    /// The shortcuts for Pause/Resume and Stop, empty where none is set.
    pub pause_key: &'a str,
    pub stop_key: &'a str,
}

/// Fills the window of `ui`. Returns what was clicked, and the buttons' tooltips.
pub(in crate::app::capture) fn bar(ui: &mut Ui, b: &Bar) -> (Option<Action>, Vec<Tip>) {
    let ctx = ui.ctx().clone();
    let look = begin_style(ui, true);
    let r = ui.max_rect();
    let painter = ui.painter().clone();
    glass(&painter, r, RADIUS, false);

    // The whole pill is the grip; the buttons lie on top of it, so a press on one never drags.
    let resp = ui.interact(r, Id::new("recbar_grip"), Sense::CLICK | Sense::DRAG);
    // Dragging the window is left to the system; it starts on the first movement.
    if resp.drag_started() {
        ctx.send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if resp.hovered() {
        ctx.set_cursor_icon(egui::CursorIcon::Grab);
    }
    let dot = pos2(r.min.x + PAD_LEFT + DOT / 2.0, r.center().y);
    painter.circle_filled(dot, DOT / 2.0, tone(b.paused));
    digits(
        &painter,
        pos2(dot.x + DOT / 2.0 + DOT_GAP, r.center().y),
        b.elapsed,
        &font(13.0, 600),
        Color32::WHITE,
    );

    // From the right.
    let mut right = r.max.x - PAD_RIGHT;
    let mut slot = || {
        let at = Rect::from_min_size(
            pos2(right - BUTTON, r.center().y - BUTTON / 2.0),
            Vec2::splat(BUTTON),
        );
        right = at.min.x - BUTTON_GAP;
        at
    };
    let cancel = slot();
    let stop = slot();
    let pause = b.can_pause.then(&mut slot);

    let mut act = None;
    let mut tips = Vec::new();
    let mut button = |ui: &mut Ui,
                      id: &str,
                      at: Rect,
                      tone: Tone,
                      icon: &Glyph,
                      tip: &str,
                      key: &str,
                      does: Action| {
        if Button::new("")
            .tone(tone)
            .icon(icon)
            .id(Id::new(id))
            .at(ui, &look, at)
            .clicked()
        {
            act = Some(does);
        }
        tips.push((
            at,
            if key.is_empty() {
                tip.to_string()
            } else {
                format!("{tip} ({key})")
            },
        ));
    };
    // In the order of the Tab key: from the left.
    if let Some(at) = pause {
        let (tip, icon) = if b.paused {
            ("Resume recording", &PLAY)
        } else {
            ("Pause recording", &PAUSE)
        };
        // One id for both, so the keyboard stays on the button.
        button(
            ui,
            "recbar_pause",
            at,
            Tone::Soft,
            icon,
            tip,
            b.pause_key,
            Action::PauseRec,
        );
    }
    button(
        ui,
        "recbar_stop",
        stop,
        Tone::Red,
        &STOP,
        "Stop recording",
        b.stop_key,
        Action::FinishRec,
    );
    button(
        ui,
        "recbar_cancel",
        cancel,
        Tone::Soft,
        &CANCEL,
        "Cancel recording",
        "",
        Action::CancelRec,
    );
    end_style(&ctx);
    (act, tips)
}
