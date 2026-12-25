//! The camera of the app icon and the menu-bar icon, drawn once for both.
//! examples/app_icon.rs uses this file too, and
//! linux/io.github.pschu13r.DyoSnap.svg has the same path.

use tiny_skia::{Path, PathBuilder, Point};

/// The middle of the camera (which spans x 124..700 and y 182..638).
pub const CENTER: (f32, f32) = (412.0, 410.0);

/// The camera silhouette with a lens of radius `lens` cut out. Fill it with
/// `FillRule::EvenOdd`.
pub fn camera(lens: f32) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(196.0, 262.0);
    pb.line_to(288.0, 262.0);
    pb.line_to(326.0, 204.0);
    arc(&mut pb, (366.0, 182.0), 48.0);
    pb.line_to(458.0, 182.0);
    arc(&mut pb, (498.0, 204.0), 48.0);
    pb.line_to(536.0, 262.0);
    pb.line_to(628.0, 262.0);
    arc(&mut pb, (700.0, 334.0), 72.0);
    pb.line_to(700.0, 566.0);
    arc(&mut pb, (628.0, 638.0), 72.0);
    pb.line_to(196.0, 638.0);
    arc(&mut pb, (124.0, 566.0), 72.0);
    pb.line_to(124.0, 334.0);
    arc(&mut pb, (196.0, 262.0), 72.0);
    pb.close();
    pb.push_circle(412.0, 440.0, lens);
    pb.finish()
}

/// A short clockwise arc of radius `r` from the last point to `to`, like SVG's
/// `a r r 0 0 1`, as one cubic curve (good up to a quarter turn).
fn arc(pb: &mut PathBuilder, to: (f32, f32), r: f32) {
    let Some(from) = pb.last_point() else { return };
    let to = Point::from_xy(to.0, to.1);
    let (dx, dy) = (to.x - from.x, to.y - from.y);
    let chord = dx.hypot(dy);
    let h = (r * r - chord * chord / 4.0).max(0.0).sqrt();
    let c = Point::from_xy(
        (from.x + to.x) / 2.0 - h * dy / chord,
        (from.y + to.y) / 2.0 + h * dx / chord,
    );
    let a0 = (from.y - c.y).atan2(from.x - c.x);
    let a1 = (to.y - c.y).atan2(to.x - c.x);
    let k = 4.0 / 3.0 * ((a1 - a0).rem_euclid(std::f32::consts::TAU) / 4.0).tan() * r;
    pb.cubic_to(
        from.x - k * a0.sin(),
        from.y + k * a0.cos(),
        to.x + k * a1.sin(),
        to.y - k * a1.cos(),
        to.x,
        to.y,
    );
}
