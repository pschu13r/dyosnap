//! Linux: what the older overlay look draws besides the area: the countdown, the crosshair
//! and the loupe. macOS has its own look (see `mac`).

use super::*;

/// Linux: the chosen area with a red frame and a countdown, before the recording starts.
/// Esc cancels; when the time is up the area is recorded. `main`: this is the screen with the
/// area. Only that one is gray, counts down and ends it; the others keep their picture as it is.
pub(super) fn countdown_overlay(ui: &mut Ui, painter: &egui::Painter, full: Rect, lr: Rect, t0: Instant, r: Rect, main: bool) -> SelectOut {
    let ctx = ui.ctx().clone();
    ctx.set_cursor_icon(egui::CursorIcon::Default);
    if ctx.input(|i| i.key_pressed(Key::Escape) || i.viewport().close_requested()) {
        return SelectOut::Cancel;
    }
    if !main {
        return SelectOut::None;
    }
    let dim = Color32::from_black_alpha(120);
    for d in [
        Rect::from_min_max(full.min, pos2(full.max.x, lr.min.y)),
        Rect::from_min_max(pos2(full.min.x, lr.max.y), full.max),
        Rect::from_min_max(pos2(full.min.x, lr.min.y), pos2(lr.min.x, lr.max.y)),
        Rect::from_min_max(pos2(lr.max.x, lr.min.y), pos2(full.max.x, lr.max.y)),
    ] {
        let d = d.intersect(full);
        if d.is_positive() {
            painter.rect_filled(d, 0.0, dim);
        }
    }
    painter.rect_stroke(lr, 0.0, Stroke::new(3.0, RED), StrokeKind::Outside);
    let elapsed = t0.elapsed();
    let left = COUNTDOWN_SECS.saturating_sub(elapsed.as_secs());
    if left == 0 {
        return SelectOut::Record(r);
    }
    let c = lr.center();
    painter.circle_filled(c, 56.0, Color32::from_black_alpha(170));
    painter.text(c, Align2::CENTER_CENTER, left.to_string(), FontId::proportional(64.0), Color32::WHITE);
    let galley = painter.layout_no_wrap("Recording starts   ·   Esc: cancel".into(), FontId::proportional(13.0), Color32::WHITE);
    let hr = Rect::from_center_size(pos2(c.x, c.y + 56.0 + 24.0), galley.size() + vec2(16.0, 8.0));
    painter.rect_filled(hr, 6.0, Color32::from_black_alpha(170));
    painter.galley(hr.min + vec2(8.0, 4.0), galley, Color32::WHITE);
    // Wake up when the number changes.
    let next = Duration::from_secs(elapsed.as_secs() + 1).saturating_sub(elapsed);
    ctx.request_repaint_after(next);
    SelectOut::None
}

/// The two lines of the crosshair, one physical pixel wide, through pixel `px` of a screen
/// whose top-left is at `origin` (in the window). Light with a dark edge: it shows on any picture.
pub(super) fn draw_crosshair(painter: &egui::Painter, full: Rect, origin: Pos2, scale: f32, px: [u32; 2]) {
    let one = 1.0 / scale;
    let (x, y) = (origin.x + px[0] as f32 * one, origin.y + px[1] as f32 * one);
    let dark = Color32::from_black_alpha(170);
    let vertical = |from: f32, to: f32| Rect::from_min_max(pos2(x + from, full.min.y), pos2(x + to, full.max.y));
    let horizontal = |from: f32, to: f32| Rect::from_min_max(pos2(full.min.x, y + from), pos2(full.max.x, y + to));
    painter.rect_filled(vertical(-one, 2.0 * one), 0.0, dark);
    painter.rect_filled(horizontal(-one, 2.0 * one), 0.0, dark);
    painter.rect_filled(vertical(0.0, one), 0.0, Color32::WHITE);
    painter.rect_filled(horizontal(0.0, one), 0.0, Color32::WHITE);
}

/// Pixels across the loupe, and points per pixel in it.
const LOUPE_PIXELS: u32 = 15;
const LOUPE_CELL: f32 = 8.0;

/// The loupe at the bottom right of the mouse (left or top where that would leave the screen):
/// 15 x 15 pixels around pixel `px`, magnified, the middle one framed, and `info` under it.
#[allow(clippy::too_many_arguments)]
pub(super) fn draw_loupe(painter: &egui::Painter, full: Rect, origin: Pos2, tex: &TextureHandle, img_size: [usize; 2], px: [u32; 2], scale: f32, info: &str) {
    let side = LOUPE_PIXELS as f32 * LOUPE_CELL;
    let galley = painter.layout_no_wrap(info.into(), FontId::proportional(13.0), Color32::WHITE);
    let info_size = galley.size() + vec2(16.0, 8.0);
    let total = vec2(side.max(info_size.x), side + 4.0 + info_size.y);
    let mouse = origin + vec2(px[0] as f32, px[1] as f32) / scale + vec2(0.5, 0.5) / scale;
    let mut pos = mouse + vec2(20.0, 20.0);
    if pos.x + total.x > full.max.x - 4.0 {
        pos.x = mouse.x - 20.0 - total.x;
    }
    if pos.y + total.y > full.max.y - 4.0 {
        pos.y = mouse.y - 20.0 - total.y;
    }
    let lrect = Rect::from_min_size(pos, vec2(side, side));
    // The pixels around the middle one. Past the edge of the picture the edge pixel repeats.
    let half = (LOUPE_PIXELS / 2) as f32;
    let (w, h) = (img_size[0].max(1) as f32, img_size[1].max(1) as f32);
    let uv = Rect::from_min_max(
        pos2((px[0] as f32 - half) / w, (px[1] as f32 - half) / h),
        pos2((px[0] as f32 + half + 1.0) / w, (px[1] as f32 + half + 1.0) / h),
    );
    painter.add(egui::epaint::RectShape::filled(lrect, 6.0, Color32::WHITE).with_texture(tex.id(), uv));
    // Faint crosshair through the middle pixel, as on the screen.
    let mid = lrect.min + vec2(half + 0.5, half + 0.5) * LOUPE_CELL;
    let cell = Rect::from_center_size(mid, vec2(LOUPE_CELL, LOUPE_CELL));
    for (a, b) in [
        (pos2(lrect.min.x, mid.y), pos2(cell.min.x, mid.y)),
        (pos2(cell.max.x, mid.y), pos2(lrect.max.x, mid.y)),
        (pos2(mid.x, lrect.min.y), pos2(mid.x, cell.min.y)),
        (pos2(mid.x, cell.max.y), pos2(mid.x, lrect.max.y)),
    ] {
        painter.line_segment([a, b], Stroke::new(3.0, Color32::from_black_alpha(50)));
        painter.line_segment([a, b], Stroke::new(1.0, Color32::from_white_alpha(130)));
    }
    painter.rect_stroke(cell, 0.0, Stroke::new(1.0, Color32::BLACK), StrokeKind::Outside);
    painter.rect_stroke(cell, 0.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
    painter.rect_stroke(lrect, 6.0, Stroke::new(2.0, Color32::from_black_alpha(220)), StrokeKind::Outside);
    painter.rect_stroke(lrect, 6.0, Stroke::new(1.0, Color32::WHITE), StrokeKind::Inside);
    let irect = Rect::from_min_size(pos2(lrect.min.x, lrect.max.y + 4.0), info_size);
    painter.rect_filled(irect, 5.0, Color32::from_black_alpha(200));
    painter.galley(irect.min + vec2(8.0, 4.0), galley, Color32::WHITE);
}
