//! Linux: the chosen area with a red frame and a countdown, before the recording starts. For
//! desktops that cannot frame the area during the recording (see `platform::frame_supported`).

use super::overlay::dim_around;
use super::*;

/// Radius of the circle with the number.
const RADIUS: f32 = 56.0;

/// Esc cancels; when the time is up the area is recorded. Without `t0` no time runs yet: the
/// screens are still being shared for the recording, only the area shows. `main`: this is the
/// screen with the area `r` (`lr` in the window). Only that one is gray, counts down and ends
/// it; the others keep their picture as it is.
pub(in crate::app::capture) fn countdown(
    ui: &mut Ui,
    painter: &egui::Painter,
    full: Rect,
    lr: Rect,
    t0: Option<Instant>,
    r: Rect,
    main: bool,
) -> SelectOut {
    let ctx = ui.ctx().clone();
    ctx.set_cursor_icon(egui::CursorIcon::Default);
    if ctx.input(|i| i.key_pressed(Key::Escape) || i.viewport().close_requested()) {
        return SelectOut::Cancel;
    }
    if !main {
        return SelectOut::None;
    }
    dim_around(painter, full, lr);
    painter.rect_stroke(lr, 0.0, Stroke::new(3.0, tone(false)), StrokeKind::Outside);
    let Some(t0) = t0 else {
        return SelectOut::None;
    };
    let elapsed = t0.elapsed();
    let left = COUNTDOWN_SECS.saturating_sub(elapsed.as_secs());
    if left == 0 {
        return SelectOut::Record(r);
    }
    let c = lr.center();
    glass(
        painter,
        Rect::from_center_size(c, Vec2::splat(2.0 * RADIUS)),
        RADIUS,
        true,
    );
    painter.text(
        c,
        Align2::CENTER_CENTER,
        left.to_string(),
        font(64.0, 600),
        Color32::WHITE,
    );
    // The hint goes with the number: below it, above it where the screen ends.
    let below = c.y + RADIUS + 12.0;
    let top = if below + 40.0 <= full.max.y - 4.0 {
        below
    } else {
        c.y - RADIUS - 12.0 - 40.0
    };
    // Far enough from the sides for the whole pill.
    let x = c.x.clamp(
        full.min.x + 130.0,
        (full.max.x - 130.0).max(full.min.x + 130.0),
    );
    let at = Rect::from_x_y_ranges(x..=x, full.min.y..=top + 40.0);
    hint(
        painter,
        at,
        0.0,
        &["Recording starts", "Esc: cancel"],
        Color32::from_rgb(0xd3, 0xd6, 0xdd),
        None,
        &[],
    );
    // Wake up when the number changes.
    let next = Duration::from_secs(elapsed.as_secs() + 1).saturating_sub(elapsed);
    ctx.request_repaint_after(next);
    SelectOut::None
}
