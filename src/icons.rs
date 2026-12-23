//! Linux: the icons of Settings and the capture overlay, drawn with simple shapes (no image
//! files needed).

use egui::{Color32, Painter, Rect, Shape, Stroke, pos2, vec2};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Icon {
    CameraPlus,
    Resize,
    Folder,
    Gear,
    Video,
    Info,
}

pub fn draw(p: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let s = rect.width().min(rect.height());
    let c = rect.center();
    let u = s / 20.0; // one unit on a 20x20 grid
    let at = |x: f32, y: f32| pos2(c.x + (x - 10.0) * u, c.y + (y - 10.0) * u);
    let st = Stroke::new(2.0 * u.max(0.8), color);
    match icon {
        Icon::CameraPlus => {
            let body = Rect::from_min_max(at(1.5, 6.0), at(14.5, 16.5));
            p.rect_filled(body, 2.0 * u, color);
            p.rect_filled(Rect::from_min_max(at(5.0, 4.0), at(10.5, 6.5)), 1.0 * u, color);
            p.circle_filled(at(8.0, 11.2), 3.6 * u, Color32::from_gray(40));
            p.circle_filled(at(8.0, 11.2), 2.0 * u, color);
            p.line_segment([at(15.5, 11.0), at(19.5, 11.0)], st);
            p.line_segment([at(17.5, 9.0), at(17.5, 13.0)], st);
        }
        Icon::Resize => {
            p.line_segment([at(5.0, 15.0), at(15.0, 5.0)], st);
            p.add(Shape::convex_polygon(
                vec![at(17.0, 3.0), at(10.5, 4.0), at(16.0, 9.5)],
                color,
                Stroke::NONE,
            ));
            p.add(Shape::convex_polygon(
                vec![at(3.0, 17.0), at(4.0, 10.5), at(9.5, 16.0)],
                color,
                Stroke::NONE,
            ));
        }
        Icon::Folder => {
            p.rect_filled(Rect::from_min_max(at(2.5, 5.0), at(9.0, 8.0)), 1.5 * u, color);
            p.rect_filled(Rect::from_min_max(at(2.5, 6.5), at(17.5, 16.0)), 1.5 * u, color);
        }
        Icon::Video => {
            p.rect_filled(Rect::from_min_max(at(1.5, 5.0), at(13.0, 15.0)), 2.0 * u, color);
            p.add(Shape::convex_polygon(vec![at(14.5, 9.0), at(18.5, 6.0), at(18.5, 14.0), at(14.5, 11.0)], color, Stroke::NONE));
        }
        Icon::Info => {
            p.circle_stroke(c, 8.5 * u, Stroke::new(1.6 * u.max(0.8), color));
            p.circle_filled(at(10.0, 5.8), 1.3 * u, color);
            p.line_segment([at(10.0, 8.6), at(10.0, 14.6)], Stroke::new(2.0 * u.max(0.8), color));
        }
        Icon::Gear => {
            for i in 0..8 {
                let a = i as f32 * std::f32::consts::TAU / 8.0;
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * 4.0 * u, c + d * 8.0 * u], Stroke::new(3.2 * u, color));
            }
            p.circle_filled(c, 6.0 * u, color);
            p.circle_filled(c, 2.6 * u, Color32::from_gray(45));
        }
    }
}
