//! The content of the recording bar, a pill in a window of its own (see `capture::rec_session`):
//! dot and time, then Pause, Stop and Cancel as round icon buttons. Its size comes from
//! `recbar`. All but the buttons drags the window.
//!
//! The window is moved here, not by the system's own drag, which lets it go off the screen
//! and over the Dock.

use super::*;
use crate::app::widgets::{Button, Glyph, Tone, begin_style, end_style, font};
use crate::platform::{self, Display};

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

/// Makes the corners of the bar's window round, gives it the tooltips `bar` returned (they
/// are the system's: egui's own would have no room in a window this small), and moves it
/// while it is dragged (`held`, also from `bar`).
pub(in crate::app::capture) fn finish_bar_window(title: &str, tips: &[Tip], held: Option<Rect>) {
    super::corners::round_window(title, f64::from(RADIUS));
    super::corners::window_tips(title, tips);
    if let (Some(held), Some(mouse)) = (held, platform::mouse_position()) {
        let screens = platform::displays();
        if let Some(at) = follow(held, mouse, &screens, platform::visible_frame) {
            // AppKit counts y upwards from the bottom of the main screen, the first one.
            let top = screens[0].bounds.max.y - at.min.y;
            super::corners::move_window(title, f64::from(at.min.x), f64::from(top));
        }
    }
}

/// Where the dragged pill goes: `held` is where it lies as seen from the pointer. It stays on
/// the screen under the pointer, on the part of it that `usable` leaves free.
fn follow(
    held: Rect,
    pointer: Pos2,
    screens: &[Display],
    usable: impl Fn(Rect) -> Rect,
) -> Option<Rect> {
    let screen = screens.get(platform::display_index_at(screens, pointer))?;
    Some(recbar::dragged(
        held,
        pointer.to_vec2(),
        usable(screen.bounds),
    ))
}

/// Where the pill, `r` in its window, lies as seen from the pointer while it is dragged by
/// `grip`.
fn held(ctx: &egui::Context, grip: &egui::Response, r: Rect) -> Option<Rect> {
    let id = grip.id.with("held");
    if grip.drag_started_by(egui::PointerButton::Primary)
        && let Some(press) = ctx.input(|i| i.pointer.press_origin())
    {
        // In screen points, should the app be zoomed.
        let zoom = ctx.zoom_factor();
        let at = ((r.min - press) * zoom).to_pos2();
        ctx.data_mut(|d| d.insert_temp(id, Rect::from_min_size(at, r.size() * zoom)));
    }
    let held = ctx.data(|d| d.get_temp::<Rect>(id))?;
    // Held off the pill (it stopped at an edge), the release can get lost on its way here:
    // the system is asked too.
    if !grip.dragged() || !platform::left_button_down() {
        ctx.data_mut(|d| d.remove::<Rect>(id));
    }
    // It follows the pointer also where no event comes.
    ctx.request_repaint();
    Some(held)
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

/// Fills the window of `ui`. Returns what was clicked, the buttons' tooltips, and where the
/// pill lies from the pointer while it is dragged (both of these for `finish_bar_window`).
pub(in crate::app::capture) fn bar(
    ui: &mut Ui,
    b: &Bar,
) -> (Option<Action>, Vec<Tip>, Option<Rect>) {
    let ctx = ui.ctx().clone();
    let look = begin_style(ui, true);
    let r = ui.max_rect();
    let painter = ui.painter().clone();
    glass(&painter, r, RADIUS, false);

    // The whole pill is the grip; the buttons lie on top of it, so a press on one never drags.
    let resp = ui.interact(r, Id::new("recbar_grip"), Sense::CLICK | Sense::DRAG);
    let held = held(&ctx, &resp, r);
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
    (act, tips, held)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two screens side by side, the right one smaller and lower.
    fn screens() -> [Display; 2] {
        [
            (pos2(0.0, 0.0), vec2(1920.0, 1200.0)),
            (pos2(1920.0, 200.0), vec2(1440.0, 900.0)),
        ]
        .map(|(at, size)| Display {
            bounds: Rect::from_min_size(at, size),
            scale: 2.0,
        })
    }

    /// A menu bar of 30 points and a Dock of 70.
    fn usable(screen: Rect) -> Rect {
        Rect::from_min_max(screen.min + vec2(0.0, 30.0), screen.max - vec2(0.0, 70.0))
    }

    /// Where the pill is when taken 44 points right of and 22 below its corner.
    fn at(x: f32, y: f32) -> Rect {
        let held = Rect::from_min_size(pos2(-44.0, -22.0), vec2(188.0, 44.0));
        follow(held, pos2(x, y), &screens(), usable).unwrap()
    }

    #[test]
    fn the_dragged_pill_follows_the_pointer() {
        assert_eq!(at(500.0, 800.0).min, pos2(456.0, 778.0));
    }

    #[test]
    fn it_stays_on_the_screen_below_the_menu_bar_and_above_the_dock() {
        assert_eq!(at(1.0, 8.0).min, pos2(4.0, 34.0));
        assert_eq!(at(900.0, 1198.0).max.y, 1200.0 - 70.0 - 4.0);
        assert_eq!(at(1.0, 600.0).min.x, 4.0);
        assert_eq!(at(1919.0, 600.0).max.x, 1916.0);
    }

    #[test]
    fn it_goes_to_the_screen_under_the_pointer() {
        assert_eq!(at(1921.0, 600.0).min, pos2(1924.0, 578.0));
        assert_eq!(at(3359.0, 1099.0).max, pos2(3356.0, 1026.0));
        assert_eq!(at(2500.0, 205.0).min.y, 234.0);
    }
}
