//! The picture being edited: a base image plus a list of shapes drawn on top.
//! Shapes stay editable; the final picture is drawn with tiny-skia only when it changes.

use ab_glyph::{Font, FontVec, PxScale, ScaleFont};
use egui::{Color32, Pos2, Rect, Vec2, pos2, vec2};
use image::RgbaImage;
use std::sync::Arc;
use tiny_skia::{
    BlendMode, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, Stroke, Transform,
};

#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Style {
    pub color: Color32,
    /// Line width in image pixels.
    pub width: f32,
}

impl Style {
    pub fn font_px(&self) -> f32 {
        10.0 + self.width * 3.0
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Shape {
    Arrow {
        a: Pos2,
        b: Pos2,
        style: Style,
    },
    Line {
        a: Pos2,
        b: Pos2,
        style: Style,
    },
    Rect {
        a: Pos2,
        b: Pos2,
        style: Style,
    },
    Ellipse {
        a: Pos2,
        b: Pos2,
        style: Style,
    },
    Pen {
        pts: Vec<Pos2>,
        style: Style,
    },
    /// `pos` is the top-left corner of the text.
    Text {
        pos: Pos2,
        text: String,
        style: Style,
    },
    /// An arrow from `pos` to `tip` (the object it points at), with text at `pos`, the arrow's tail.
    Callout {
        tip: Pos2,
        pos: Pos2,
        text: String,
        style: Style,
    },
    Blur {
        a: Pos2,
        b: Pos2,
    },
    /// A numbered circle for steps (1, 2, 3 …). `pos` is its centre.
    Step {
        pos: Pos2,
        n: u32,
        style: Style,
    },
    /// A see-through stroke that marks text, like a highlighter pen on paper.
    Highlight {
        pts: Vec<Pos2>,
        style: Style,
    },
}

pub fn rect_of(a: Pos2, b: Pos2) -> Rect {
    Rect::from_two_pos(a, b)
}

fn seg_dist(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 < 1e-6 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

impl Shape {
    pub fn style(&self) -> Option<Style> {
        match self {
            Shape::Arrow { style, .. }
            | Shape::Line { style, .. }
            | Shape::Rect { style, .. }
            | Shape::Ellipse { style, .. }
            | Shape::Pen { style, .. }
            | Shape::Text { style, .. }
            | Shape::Callout { style, .. }
            | Shape::Step { style, .. }
            | Shape::Highlight { style, .. } => Some(*style),
            Shape::Blur { .. } => None,
        }
    }

    pub fn set_style(&mut self, s: Style) {
        match self {
            Shape::Arrow { style, .. }
            | Shape::Line { style, .. }
            | Shape::Rect { style, .. }
            | Shape::Ellipse { style, .. }
            | Shape::Pen { style, .. }
            | Shape::Text { style, .. }
            | Shape::Callout { style, .. }
            | Shape::Step { style, .. }
            | Shape::Highlight { style, .. } => *style = s,
            Shape::Blur { .. } => {}
        }
    }

    pub fn translate(&mut self, d: Vec2) {
        match self {
            Shape::Arrow { a, b, .. }
            | Shape::Line { a, b, .. }
            | Shape::Rect { a, b, .. }
            | Shape::Ellipse { a, b, .. }
            | Shape::Blur { a, b } => {
                *a += d;
                *b += d;
            }
            Shape::Pen { pts, .. } | Shape::Highlight { pts, .. } => {
                pts.iter_mut().for_each(|p| *p += d)
            }
            Shape::Text { pos, .. } | Shape::Step { pos, .. } => *pos += d,
            Shape::Callout { tip, pos, .. } => {
                *tip += d;
                *pos += d;
            }
        }
    }

    /// The points that define a shape's size: both ends of an arrow or line, or the
    /// corners of a rectangle, oval or blur area (top-left, top-right, bottom-right,
    /// bottom-left). Empty for every other shape, which can only be moved.
    pub fn geometry_points(&self) -> Vec<Pos2> {
        match self {
            Shape::Arrow { a, b, .. } | Shape::Line { a, b, .. } => vec![*a, *b],
            Shape::Rect { a, b, .. } | Shape::Ellipse { a, b, .. } | Shape::Blur { a, b } => {
                corners(rect_of(*a, *b))
            }
            _ => Vec::new(),
        }
    }

    /// The selection frame in image pixels: the visible ink plus `air`. A blur area is
    /// framed flush.
    pub fn frame(&self, font: &FontVec, air: f32) -> Rect {
        match self {
            Shape::Blur { .. } => self.bounds(font),
            _ => self.bounds(font).expand(air),
        }
    }

    /// Where the handles are drawn and grabbed, in the order of `geometry_points`: on
    /// the end points of an arrow or line, else on the corners of the selection frame.
    pub fn handle_points(&self, font: &FontVec, air: f32) -> Vec<Pos2> {
        match self {
            Shape::Rect { .. } | Shape::Ellipse { .. } | Shape::Blur { .. } => {
                corners(self.frame(font, air))
            }
            _ => self.geometry_points(),
        }
    }

    /// The handle closest to `p` within `tol`, if any.
    pub fn handle_at(&self, p: Pos2, tol: f32, font: &FontVec, air: f32) -> Option<usize> {
        self.handle_points(font, air)
            .iter()
            .enumerate()
            .map(|(i, h)| (i, h.distance(p)))
            .filter(|(_, d)| *d <= tol)
            .min_by(|x, y| x.1.total_cmp(&y.1))
            .map(|(i, _)| i)
    }

    /// A copy with geometry point `h` moved to `p`. A rectangle or oval keeps the opposite
    /// corner fixed, and with `square` the result is a square or circle.
    pub fn with_handle_moved(&self, h: usize, p: Pos2, square: bool) -> Shape {
        let mut s = self.clone();
        let pts = self.geometry_points();
        match &mut s {
            Shape::Arrow { a, b, .. } | Shape::Line { a, b, .. } => match h {
                0 => *a = p,
                1 => *b = p,
                _ => {}
            },
            Shape::Rect { a, b, .. } | Shape::Ellipse { a, b, .. } | Shape::Blur { a, b }
                if h < 4 =>
            {
                let fixed = pts[(h + 2) % 4];
                let mut p = p;
                if square {
                    let d = p - fixed;
                    let m = d.x.abs().max(d.y.abs());
                    let sign = |v: f32| if v < 0.0 { -1.0 } else { 1.0 };
                    p = fixed + vec2(m * sign(d.x), m * sign(d.y));
                }
                *a = fixed;
                *b = p;
            }
            _ => {}
        }
        s
    }

    /// Whether the point (in image pixels) touches this shape.
    pub fn hit(&self, p: Pos2, tol: f32, font: &FontVec) -> bool {
        match self {
            Shape::Arrow { a, b, style } | Shape::Line { a, b, style } => {
                seg_dist(p, *a, *b) <= tol + style.width
            }
            Shape::Rect { a, b, style } => {
                let r = rect_of(*a, *b);
                let outer = r.expand(tol + style.width);
                let inner = r.shrink(tol + style.width);
                outer.contains(p) && !(inner.is_positive() && inner.contains(p))
            }
            Shape::Ellipse { a, b, style } => {
                let r = rect_of(*a, *b);
                let c = r.center();
                let (rx, ry) = (r.width() / 2.0, r.height() / 2.0);
                if rx < 1.0 || ry < 1.0 {
                    return r.expand(tol).contains(p);
                }
                let d = ((p.x - c.x) / rx).powi(2) + ((p.y - c.y) / ry).powi(2);
                let band = (tol + style.width) / rx.min(ry);
                (d.sqrt() - 1.0).abs() <= band
            }
            Shape::Pen { pts, style } => pts
                .windows(2)
                .any(|w| seg_dist(p, w[0], w[1]) <= tol + style.width),
            Shape::Callout {
                tip,
                pos,
                text,
                style,
            } => {
                callout_text_rect(font, *pos, *tip, text, style)
                    .expand(tol)
                    .contains(p)
                    || seg_dist(p, *pos, *tip) <= tol + style.width
            }
            Shape::Highlight { pts, style } => {
                let r = tol + highlight_width(style) / 2.0;
                if pts.len() == 1 {
                    return p.distance(pts[0]) <= r;
                }
                pts.windows(2).any(|w| seg_dist(p, w[0], w[1]) <= r)
            }
            Shape::Step { pos, style, .. } => p.distance(*pos) <= step_radius(style) + tol,
            // The whole text box counts, not only the letters.
            Shape::Text { pos, text, style } => {
                let layout = Rect::from_min_size(*pos, measure_text(font, style.font_px(), text));
                layout.union(self.bounds(font)).expand(tol).contains(p)
            }
            Shape::Blur { .. } => self.bounds(font).expand(tol).contains(p),
        }
    }

    /// The extent of the visible ink in the final picture.
    pub fn bounds(&self, font: &FontVec) -> Rect {
        match self {
            Shape::Arrow { a, b, style } => arrow_bounds(*a, *b, style),
            Shape::Line { a, b, .. } | Shape::Rect { a, b, .. } | Shape::Ellipse { a, b, .. } => {
                stroked_bounds(self).unwrap_or_else(|| rect_of(*a, *b))
            }
            Shape::Blur { a, b } => rect_of(*a, *b),
            // Not through the stroker: these are asked for every frame and can be long.
            Shape::Pen { pts, style } => {
                let mut r = Rect::NOTHING;
                pts.iter().for_each(|p| r.extend_with(*p));
                r.expand(stroke(style.width).width / 2.0)
            }
            Shape::Highlight { pts, style } => highlight_bounds(pts, highlight_width(style)),
            Shape::Step { pos, style, .. } => {
                let r = step_radius(style);
                Rect::from_center_size(*pos, Vec2::splat(r * 2.0 + step_ring_width(r)))
            }
            Shape::Text { pos, text, style } => {
                let px = style.font_px();
                let ink = text_ink(font, px, *pos, text);
                if ink.is_positive() {
                    ink
                } else {
                    Rect::from_min_size(*pos, measure_text(font, px, text))
                }
            }
            Shape::Callout {
                tip,
                pos,
                text,
                style,
            } => {
                let at = callout_text_rect(font, *pos, *tip, text, style).min;
                let ink = text_ink(font, style.font_px(), at, text);
                let arrow = arrow_bounds(*pos, *tip, style);
                if ink.is_positive() {
                    arrow.union(ink)
                } else {
                    arrow
                }
            }
        }
    }
}

fn corners(r: Rect) -> Vec<Pos2> {
    vec![
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
    ]
}

/// The extent of a stroke with flat ends and round joins.
fn highlight_bounds(pts: &[Pos2], width: f32) -> Rect {
    let r = width / 2.0;
    let mut out = Rect::NOTHING;
    let mut before: Option<Vec2> = None;
    for w in pts.windows(2) {
        let d = (w[1] - w[0]).normalized();
        if d == Vec2::ZERO {
            continue;
        }
        let n = d.rot90() * r;
        for p in [w[0] + n, w[0] - n, w[1] + n, w[1] - n] {
            out.extend_with(p);
        }
        // The round join, on the outer side of the turn.
        if let Some(d0) = before {
            let cross = |a: Vec2, b: Vec2| a.x * b.y - a.y * b.x;
            let turn = cross(d0, d);
            let side = if turn > 0.0 { -1.0 } else { 1.0 };
            let (n0, n1) = (d0.rot90() * side, d.rot90() * side);
            for axis in [Vec2::X, Vec2::Y, -Vec2::X, -Vec2::Y] {
                let inside = if turn.abs() < 1e-6 {
                    d0.dot(d) < 0.0 && axis.dot(d0) > 0.0
                } else {
                    cross(n0, axis) * cross(n0, n1) >= 0.0 && cross(axis, n1) * cross(n0, n1) >= 0.0
                };
                if inside {
                    out.extend_with(w[0] + axis * r);
                }
            }
        }
        before = Some(d);
    }
    if before.is_none() {
        dot_bounds(pts, width)
    } else {
        out
    }
}

/// A pen or highlighter stroke that never left its first spot.
fn dot_bounds(pts: &[Pos2], width: f32) -> Rect {
    pts.first().map_or(Rect::NOTHING, |p| {
        Rect::from_center_size(*p, Vec2::splat(width))
    })
}

fn line_path(a: Pos2, b: Pos2) -> Option<Path> {
    let mut pb = PathBuilder::new();
    pb.move_to(a.x, a.y);
    pb.line_to(b.x, b.y);
    pb.finish()
}

/// `None` when all points are the same spot.
fn polyline(pts: &[Pos2]) -> Option<Path> {
    let (first, rest) = pts.split_first()?;
    if rest.iter().all(|p| p == first) {
        return None;
    }
    let mut pb = PathBuilder::new();
    pb.move_to(first.x, first.y);
    for p in rest {
        pb.line_to(p.x, p.y);
    }
    pb.finish()
}

/// Flat ends, so the highlighter goes exactly from where it starts to where it ends.
fn highlight_stroke(style: &Style) -> Stroke {
    let mut st = stroke(highlight_width(style));
    st.line_cap = LineCap::Butt;
    st
}

fn highlight_color(c: Color32) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), HIGHLIGHT_ALPHA)
}

/// The path of a shape that is one stroke, and how it is stroked.
fn stroked(s: &Shape) -> Option<(Path, Stroke)> {
    let skia = |a: Pos2, b: Pos2| {
        let r = rect_of(a, b);
        tiny_skia::Rect::from_ltrb(r.min.x, r.min.y, r.max.x, r.max.y)
    };
    Some(match s {
        Shape::Line { a, b, style } => (line_path(*a, *b)?, stroke(style.width)),
        Shape::Rect { a, b, style } => {
            let mut st = stroke(style.width);
            st.line_join = LineJoin::Miter;
            (PathBuilder::from_rect(skia(*a, *b)?), st)
        }
        Shape::Ellipse { a, b, style } => {
            (PathBuilder::from_oval(skia(*a, *b)?)?, stroke(style.width))
        }
        Shape::Pen { pts, style } => (polyline(pts)?, stroke(style.width)),
        Shape::Highlight { pts, style } => (polyline(pts)?, highlight_stroke(style)),
        _ => return None,
    })
}

fn path_bounds(p: &Path) -> Option<Rect> {
    let r = p.compute_tight_bounds()?;
    Some(Rect::from_min_max(
        pos2(r.left(), r.top()),
        pos2(r.right(), r.bottom()),
    ))
}

fn stroked_bounds(s: &Shape) -> Option<Rect> {
    let (path, st) = stroked(s)?;
    path_bounds(&path.stroke(&st, 1.0)?)
}

fn arrow_bounds(a: Pos2, b: Pos2, style: &Style) -> Rect {
    let (end, head) = arrow_geometry(a, b, style);
    let shaft =
        line_path(a, end).and_then(|p| path_bounds(&p.stroke(&stroke(arrow_dims(style).0), 1.0)?));
    head.iter()
        .fold(shaft.unwrap_or(Rect::NOTHING), |mut r, p| {
            r.extend_with(*p);
            r
        })
}

/// Width of the white ring around a numbered marker of radius `r`.
fn step_ring_width(r: f32) -> f32 {
    (r * 0.1).max(1.0)
}

/// The box around the letters of `text`, drawn with its top-left corner at `origin`.
pub fn text_ink(font: &FontVec, px: f32, origin: Pos2, text: &str) -> Rect {
    let sf = font.as_scaled(PxScale::from(px));
    let line_h = sf.height() + sf.line_gap();
    let mut ink = Rect::NOTHING;
    for (li, line) in text.split('\n').enumerate() {
        let mut x = origin.x;
        let y = origin.y + sf.ascent() + li as f32 * line_h;
        let mut prev = None;
        for c in line.chars() {
            let id = sf.glyph_id(c);
            if let Some(p) = prev {
                x += sf.kern(p, id);
            }
            let glyph = id.with_scale_and_position(PxScale::from(px), ab_glyph::point(x, y));
            if let Some(o) = font.outline_glyph(glyph) {
                let b = o.px_bounds();
                ink = ink.union(Rect::from_min_max(
                    pos2(b.min.x, b.min.y),
                    pos2(b.max.x, b.max.y),
                ));
            }
            x += sf.h_advance(id);
            prev = Some(id);
        }
    }
    ink
}

/// The radius of a numbered marker: it grows with the thickness slider, like text does.
pub fn step_radius(style: &Style) -> f32 {
    style.font_px() * 0.75
}

/// The size of the number inside a marker.
pub fn step_font_px(style: &Style) -> f32 {
    step_radius(style) * 1.15
}

/// White numbers on dark colours, black ones on light colours (yellow, white).
pub fn step_text_color(c: Color32) -> Color32 {
    let lum = 0.2126 * c.r() as f32 + 0.7152 * c.g() as f32 + 0.0722 * c.b() as f32;
    if lum > 160.0 {
        Color32::BLACK
    } else {
        Color32::WHITE
    }
}

/// The next free marker number: one more than the highest one in the picture.
pub fn next_step(shapes: &[Shape]) -> u32 {
    shapes
        .iter()
        .filter_map(|s| {
            if let Shape::Step { n, .. } = s {
                Some(*n)
            } else {
                None
            }
        })
        .max()
        .unwrap_or(0)
        + 1
}

/// Where to put a number's top-left corner so its digits sit in the middle of the
/// marker. Uses the glyph outlines, because digits have no descender.
pub fn step_text_origin(font: &FontVec, px: f32, center: Pos2, text: &str) -> Pos2 {
    let ink = text_ink(font, px, Pos2::ZERO, text);
    if !ink.is_positive() {
        return center;
    }
    center - ink.center().to_vec2()
}

/// How wide the highlighter is: wide enough to cover a line of text.
pub fn highlight_width(style: &Style) -> f32 {
    style.width * 4.0 + 10.0
}

/// How strong the highlighter colour is (it is multiplied with the picture below).
pub const HIGHLIGHT_ALPHA: u8 = 130;

/// Where the text of an arrow-with-text sits: just behind the arrow's tail,
/// on the side facing away from the object the arrow points at.
pub fn callout_text_rect(font: &FontVec, tail: Pos2, tip: Pos2, text: &str, style: &Style) -> Rect {
    let size = measure_text(
        font,
        style.font_px(),
        if text.is_empty() { "M" } else { text },
    );
    let d = tip - tail;
    let gap = style.font_px() * 0.3 + style.width;
    let min = if d.x.abs() >= d.y.abs() {
        if d.x >= 0.0 {
            pos2(tail.x - size.x - gap, tail.y - size.y / 2.0)
        } else {
            pos2(tail.x + gap, tail.y - size.y / 2.0)
        }
    } else if d.y >= 0.0 {
        pos2(tail.x - size.x / 2.0, tail.y - size.y - gap)
    } else {
        pos2(tail.x - size.x / 2.0, tail.y + gap)
    };
    Rect::from_min_size(min, size)
}

#[derive(Clone)]
pub struct Doc {
    pub base: Arc<RgbaImage>,
    pub shapes: Vec<Shape>,
}

impl Doc {
    pub fn size(&self) -> Vec2 {
        vec2(self.base.width() as f32, self.base.height() as f32)
    }
}

// ---------------------------------------------------------------- text

/// How much bigger egui must draw this font so that a size of `px` matches the final
/// picture. ab_glyph treats a size as the height from descender to ascender, egui
/// treats it as the em size (`units_per_em`), which is smaller for most fonts.
pub fn egui_size_factor(font: &FontVec) -> f32 {
    let h = font.height_unscaled();
    match font.units_per_em() {
        Some(u) if u > 0.0 && h > 0.0 => u / h,
        _ => 1.0,
    }
}

pub fn measure_text(font: &FontVec, px: f32, text: &str) -> Vec2 {
    let sf = font.as_scaled(PxScale::from(px));
    let line_h = sf.height() + sf.line_gap();
    let mut w: f32 = 0.0;
    let lines: Vec<&str> = text.split('\n').collect();
    for line in &lines {
        let mut x = 0.0;
        let mut prev = None;
        for c in line.chars() {
            let id = sf.glyph_id(c);
            if let Some(p) = prev {
                x += sf.kern(p, id);
            }
            x += sf.h_advance(id);
            prev = Some(id);
        }
        w = w.max(x);
    }
    vec2(w.ceil().max(px * 0.3), (line_h * lines.len() as f32).ceil())
}

fn draw_text(pm: &mut Pixmap, font: &FontVec, px: f32, origin: Pos2, text: &str, color: Color32) {
    let sf = font.as_scaled(PxScale::from(px));
    let line_h = sf.height() + sf.line_gap();
    let (w, h) = (pm.width() as i32, pm.height() as i32);
    let data = pm.data_mut();
    for (li, line) in text.split('\n').enumerate() {
        let mut x = origin.x;
        let y = origin.y + sf.ascent() + li as f32 * line_h;
        let mut prev = None;
        for c in line.chars() {
            let id = sf.glyph_id(c);
            if let Some(p) = prev {
                x += sf.kern(p, id);
            }
            let glyph = id.with_scale_and_position(PxScale::from(px), ab_glyph::point(x, y));
            x += sf.h_advance(id);
            prev = Some(id);
            let Some(outlined) = font.outline_glyph(glyph) else {
                continue;
            };
            let bb = outlined.px_bounds();
            outlined.draw(|gx, gy, cov| {
                let ix = bb.min.x as i32 + gx as i32;
                let iy = bb.min.y as i32 + gy as i32;
                if ix < 0 || iy < 0 || ix >= w || iy >= h {
                    return;
                }
                let a = (cov.clamp(0.0, 1.0) * color.a() as f32 / 255.0).clamp(0.0, 1.0);
                let i = ((iy * w + ix) * 4) as usize;
                let src = [color.r() as f32, color.g() as f32, color.b() as f32, 255.0];
                for k in 0..4 {
                    let d = data[i + k] as f32;
                    data[i + k] = (src[k] * a + d * (1.0 - a)).round() as u8;
                }
            });
        }
    }
}

// ---------------------------------------------------------------- render

fn paint(c: Color32) -> Paint<'static> {
    let mut p = Paint::default();
    // Color32 keeps its colour multiplied by alpha; tiny-skia wants it without.
    let [r, g, b, a] = c.to_srgba_unmultiplied();
    p.set_color_rgba8(r, g, b, a);
    p.anti_alias = true;
    p
}

fn stroke(width: f32) -> Stroke {
    Stroke {
        width: width.max(0.5),
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    }
}

/// Arrow sizes: the shaft is exactly as thick as every other stroke of the
/// same slider setting, the head grows with it.
pub fn arrow_dims(style: &Style) -> (f32, f32) {
    (style.width, style.width * 2.5 + 8.0)
}

/// Arrow geometry shared by the final picture and the live preview:
/// returns the end of the shaft and the three head points.
pub fn arrow_geometry(a: Pos2, b: Pos2, style: &Style) -> (Pos2, [Pos2; 3]) {
    let (line_w, head) = arrow_dims(style);
    let d = b - a;
    let len = d.length().max(0.001);
    let dir = d / len;
    let perp = vec2(-dir.y, dir.x);
    let head_len = head.min(len * 0.6).max(line_w * 1.5);
    let head_w = head_len * 0.5;
    let base = b - dir * head_len;
    let shaft_end = b - dir * head_len * 0.7;
    (shaft_end, [b, base + perp * head_w, base - perp * head_w])
}

/// Edge length of a mosaic block for a blur area of `w` × `h` pixels in a picture
/// `image_w` pixels wide. It grows with the area without an upper limit: at most 3 blocks
/// fit across the short side, so large text or a face that fills the area cannot be made
/// out. In small areas the blocks grow with the picture instead, up to half the short side.
fn mosaic_block(image_w: usize, w: usize, h: usize) -> usize {
    let short = w.min(h);
    let least = (image_w / 80).max(16);
    (short / 3).max(least.min(short / 2)).max(1)
}

/// Replaces each block of a `w` × `h` area with its average colour. The area is split
/// evenly, so no block at an edge is thinner than `block` and keeps more detail.
fn mosaic(buf: &mut [[u32; 4]], w: usize, h: usize, block: usize) {
    let (nx, ny) = ((w / block).max(1), (h / block).max(1));
    for by in 0..ny {
        let ys = by * h / ny..(by + 1) * h / ny;
        for bx in 0..nx {
            let xs = bx * w / nx..(bx + 1) * w / nx;
            let mut sum = [0u64; 4];
            for y in ys.clone() {
                for p in &buf[y * w + xs.start..y * w + xs.end] {
                    for k in 0..4 {
                        sum[k] += u64::from(p[k]);
                    }
                }
            }
            let n = (xs.len() * ys.len()) as u64;
            let avg = sum.map(|s| ((s + n / 2) / n) as u32);
            for y in ys.clone() {
                buf[y * w + xs.start..y * w + xs.end].fill(avg);
            }
        }
    }
}

/// Makes an area unreadable: a coarse mosaic, then a blur that softens its edges. The
/// blur only sees the block colours, so it cannot bring back anything of the picture.
fn blur_region(pm: &mut Pixmap, r: Rect) {
    let (w, h) = (pm.width() as i32, pm.height() as i32);
    let x0 = (r.min.x.floor() as i32).clamp(0, w);
    let y0 = (r.min.y.floor() as i32).clamp(0, h);
    let x1 = (r.max.x.ceil() as i32).clamp(0, w);
    let y1 = (r.max.y.ceil() as i32).clamp(0, h);
    let (rw, rh) = ((x1 - x0) as usize, (y1 - y0) as usize);
    if rw < 2 || rh < 2 {
        return;
    }
    let block = mosaic_block(w as usize, rw, rh);
    let data = pm.data_mut();
    let mut buf: Vec<[u32; 4]> = Vec::with_capacity(rw * rh);
    for y in 0..rh {
        for x in 0..rw {
            let i = (((y0 as usize + y) * w as usize) + x0 as usize + x) * 4;
            buf.push([
                data[i] as u32,
                data[i + 1] as u32,
                data[i + 2] as u32,
                data[i + 3] as u32,
            ]);
        }
    }
    mosaic(&mut buf, rw, rh, block);
    let radius = block / 3;
    let mut tmp = buf.clone();
    for _ in 0..3 {
        blur_pass(&buf, &mut tmp, rw, rh, radius, true);
        blur_pass(&tmp, &mut buf, rw, rh, radius, false);
    }
    for y in 0..rh {
        for x in 0..rw {
            let i = (((y0 as usize + y) * w as usize) + x0 as usize + x) * 4;
            let p = buf[y * rw + x];
            data[i] = p[0] as u8;
            data[i + 1] = p[1] as u8;
            data[i + 2] = p[2] as u8;
            data[i + 3] = p[3] as u8;
        }
    }
}

fn blur_pass(src: &[[u32; 4]], dst: &mut [[u32; 4]], w: usize, h: usize, r: usize, horiz: bool) {
    let (outer, inner) = if horiz { (h, w) } else { (w, h) };
    let idx = |o: usize, i: usize| if horiz { o * w + i } else { i * w + o };
    for o in 0..outer {
        let mut sum = [0u32; 4];
        let get = |i: isize| src[idx(o, i.clamp(0, inner as isize - 1) as usize)];
        let r = r as isize;
        for i in -r..=r {
            let p = get(i);
            for k in 0..4 {
                sum[k] += p[k];
            }
        }
        let n = (2 * r + 1) as u32;
        for i in 0..inner as isize {
            let out = &mut dst[idx(o, i as usize)];
            for k in 0..4 {
                out[k] = sum[k] / n;
            }
            let add = get(i + r + 1);
            let sub = get(i - r);
            for k in 0..4 {
                sum[k] = sum[k] + add[k] - sub[k];
            }
        }
    }
}

fn draw_arrow(pm: &mut Pixmap, a: Pos2, b: Pos2, style: &Style, t: Transform) {
    let (end, head) = arrow_geometry(a, b, style);
    let line_w = arrow_dims(style).0;
    if let Some(path) = line_path(a, end) {
        pm.stroke_path(&path, &paint(style.color), &stroke(line_w), t, None);
    }
    let mut pb = PathBuilder::new();
    pb.move_to(head[0].x, head[0].y);
    pb.line_to(head[1].x, head[1].y);
    pb.line_to(head[2].x, head[2].y);
    pb.close();
    if let Some(path) = pb.finish() {
        pm.fill_path(&path, &paint(style.color), FillRule::Winding, t, None);
    }
}

/// `t` only scales and shifts: from image pixels to the pixels of `pm`.
fn draw_shape(pm: &mut Pixmap, s: &Shape, font: &FontVec, t: Transform) {
    let text_at = |pm: &mut Pixmap, px: f32, origin: Pos2, text: &str, color: Color32| {
        let origin = pos2(origin.x * t.sx + t.tx, origin.y * t.sy + t.ty);
        draw_text(pm, font, px * t.sx, origin, text, color);
    };
    match s {
        Shape::Arrow { a, b, style } => draw_arrow(pm, *a, *b, style, t),
        Shape::Callout {
            tip,
            pos,
            text,
            style,
        } => {
            draw_arrow(pm, *pos, *tip, style, t);
            let r = callout_text_rect(font, *pos, *tip, text, style);
            text_at(pm, style.font_px(), r.min, text, style.color);
        }
        Shape::Line { style, .. } | Shape::Rect { style, .. } | Shape::Ellipse { style, .. } => {
            if let Some((path, st)) = stroked(s) {
                pm.stroke_path(&path, &paint(style.color), &st, t, None);
            }
        }
        Shape::Pen { pts, style } => {
            if let Some((path, st)) = stroked(s) {
                pm.stroke_path(&path, &paint(style.color), &st, t, None);
            } else if let Some(p) = pts.first()
                && let Some(path) =
                    PathBuilder::from_circle(p.x, p.y, stroke(style.width).width / 2.0)
            {
                pm.fill_path(&path, &paint(style.color), FillRule::Winding, t, None);
            }
        }
        Shape::Text { pos, text, style } => {
            // Flat text: no shadow or outline.
            text_at(pm, style.font_px(), *pos, text, style.color);
        }
        Shape::Blur { a, b } => blur_region(pm, rect_of(*a, *b)),
        Shape::Step { pos, n, style } => {
            let r = step_radius(style);
            if let Some(path) = PathBuilder::from_circle(pos.x, pos.y, r) {
                pm.fill_path(&path, &paint(style.color), FillRule::Winding, t, None);
                // A thin white ring keeps the marker visible on dark and busy pictures.
                pm.stroke_path(
                    &path,
                    &paint(Color32::WHITE),
                    &stroke(step_ring_width(r)),
                    t,
                    None,
                );
            }
            let px = step_font_px(style);
            let text = n.to_string();
            let origin = step_text_origin(font, px, *pos, &text);
            text_at(pm, px, origin, &text, step_text_color(style.color));
        }
        Shape::Highlight { pts, style } => {
            let mut p = paint(highlight_color(style.color));
            // Multiply: dark text below stays dark, white paper takes the colour.
            p.blend_mode = BlendMode::Multiply;
            if let Some((path, st)) = stroked(s) {
                pm.stroke_path(&path, &p, &st, t, None);
            } else if !pts.is_empty() {
                // A single spot: a square dot.
                let r = dot_bounds(pts, highlight_width(style));
                if let Some(r) = tiny_skia::Rect::from_ltrb(r.min.x, r.min.y, r.max.x, r.max.y) {
                    pm.fill_rect(r, &p, t, None);
                }
            }
        }
    }
}

/// One shape alone on a transparent ground, drawn by the same code as the final picture
/// at `scale`, and the image area it covers. Shown while a shape is moved, where egui
/// would draw it differently. Not clipped to the picture, so it can be shifted.
pub fn patch(s: &Shape, font: &FontVec, scale: f32) -> Option<(egui::ColorImage, Rect)> {
    let b = s.bounds(font).expand(2.0 / scale);
    if !b.is_positive() {
        return None;
    }
    // A shape dragged far off the picture must still fit into a texture.
    let scale = scale.min(8000.0 / b.size().max_elem());
    let min = (b.min.to_vec2() * scale).floor();
    let size = (b.max.to_vec2() * scale).ceil() - min;
    let mut pm = Pixmap::new(size.x as u32, size.y as u32)?;
    draw_shape(
        &mut pm,
        s,
        font,
        Transform::from_row(scale, 0.0, 0.0, scale, -min.x, -min.y),
    );
    let img = egui::ColorImage::from_rgba_premultiplied(
        [pm.width() as usize, pm.height() as usize],
        pm.data(),
    );
    Some((
        img,
        Rect::from_min_size((min / scale).to_pos2(), size / scale),
    ))
}

/// A pen or highlighter stroke while it is drawn: only what is new gets stroked, at the
/// resolution of the screen and for the visible part of the picture, so that a frame
/// costs the same however long the stroke already is.
pub struct LiveStroke {
    /// How much of each pixel the stroke covers, row by row. Painting the colour only
    /// afterwards keeps a see-through stroke even where segments overlap.
    cover: Vec<u8>,
    size: [usize; 2],
    /// The top-left corner of `cover`, in image pixels times `scale`.
    origin: Vec2,
    scale: f32,
    view: Rect,
    highlight: bool,
    style: Style,
    /// How many points are in `cover`, and the first and last of them.
    drawn: usize,
    ends: [Pos2; 2],
}

fn stroke_of(s: &Shape) -> Option<(&[Pos2], Style, bool)> {
    match s {
        Shape::Pen { pts, style } => Some((pts, *style, false)),
        Shape::Highlight { pts, style } => Some((pts, *style, true)),
        _ => None,
    }
}

impl LiveStroke {
    /// An empty one for the pen or highlighter stroke `s`; `view` is the visible part of
    /// the picture, `scale` the screen pixels per image pixel.
    pub fn new(s: &Shape, view: Rect, scale: f32) -> Option<Self> {
        let (_, style, highlight) = stroke_of(s)?;
        let origin = (view.min.to_vec2() * scale).floor();
        let size = (view.max.to_vec2() * scale).ceil() - origin;
        let size = [size.x as usize, size.y as usize];
        if size.contains(&0) {
            return None;
        }
        let cover = vec![0; size[0] * size[1]];
        Some(Self {
            cover,
            size,
            origin,
            scale,
            view,
            highlight,
            style,
            drawn: 0,
            ends: [Pos2::ZERO; 2],
        })
    }

    /// Whether `s` is the stroke drawn so far with nothing but points added to it.
    pub fn continues(&self, s: &Shape, view: Rect, scale: f32) -> bool {
        stroke_of(s).is_some_and(|(pts, style, highlight)| {
            (highlight, style, view, scale) == (self.highlight, self.style, self.view, self.scale)
                && (self.drawn == 0
                    || (pts.first() == Some(&self.ends[0])
                        && pts.get(self.drawn - 1) == Some(&self.ends[1])))
        })
    }

    pub fn size(&self) -> [usize; 2] {
        self.size
    }

    /// The image area the pixels cover.
    pub fn area(&self) -> Rect {
        let [w, h] = self.size();
        Rect::from_min_size(
            (self.origin / self.scale).to_pos2(),
            vec2(w as f32, h as f32) / self.scale,
        )
    }

    /// Strokes the new points of `s` and returns the pixels that changed, with their
    /// place in the whole of `size`.
    pub fn add(&mut self, s: &Shape) -> Option<([usize; 2], egui::ColorImage)> {
        let (pts, ..) = stroke_of(s)?;
        if pts.len() <= self.drawn {
            return None;
        }
        // From one point back for the round join there; the pen's round end covers it.
        let back = if self.highlight { 2 } else { 1 };
        let new = &pts[self.drawn.saturating_sub(back)..];
        let path = polyline(new)?;
        self.drawn = pts.len();
        self.ends = [pts[0], pts[pts.len() - 1]];
        let st = if self.highlight {
            highlight_stroke(&self.style)
        } else {
            stroke(self.style.width)
        };
        let mut r = Rect::NOTHING;
        new.iter()
            .for_each(|p| r.extend_with((p.to_vec2() * self.scale - self.origin).to_pos2()));
        let r = r.expand(st.width / 2.0 * self.scale + 2.0);
        let [w, h] = self.size();
        let (x0, y0) = (
            (r.min.x.floor().max(0.0) as usize).min(w),
            (r.min.y.floor().max(0.0) as usize).min(h),
        );
        let (x1, y1) = (
            (r.max.x.ceil().max(0.0) as usize).min(w),
            (r.max.y.ceil().max(0.0) as usize).min(h),
        );
        if x1 <= x0 || y1 <= y0 {
            return None;
        }
        // The new part on its own, then the larger cover of each pixel: stroked over what
        // is there, the soft edges would get heavier where segments meet.
        let mut part = Pixmap::new((x1 - x0) as u32, (y1 - y0) as u32)?;
        let shift = self.origin + vec2(x0 as f32, y0 as f32);
        let t = Transform::from_row(self.scale, 0.0, 0.0, self.scale, -shift.x, -shift.y);
        part.stroke_path(&path, &paint(Color32::WHITE), &st, t, None);
        let color = if self.highlight {
            highlight_color(self.style.color)
        } else {
            self.style.color
        };
        // One colour for each degree of cover.
        let shades: [Color32; 256] = std::array::from_fn(|a| {
            let f = |v: u8| ((v as usize * a + 127) / 255) as u8;
            Color32::from_rgba_premultiplied(f(color.r()), f(color.g()), f(color.b()), f(color.a()))
        });
        let mut pixels = Vec::with_capacity((x1 - x0) * (y1 - y0));
        for (y, new) in (y0..y1).zip(part.data().chunks_exact((x1 - x0) * 4)) {
            let row = &mut self.cover[y * w + x0..y * w + x1];
            for (c, p) in row.iter_mut().zip(new.as_chunks::<4>().0) {
                *c = (*c).max(p[3]);
                pixels.push(shades[*c as usize]);
            }
        }
        Some(([x0, y0], egui::ColorImage::new([x1 - x0, y1 - y0], pixels)))
    }
}

/// Draws the base picture with all shapes (optionally leaving one out).
pub fn render(doc: &Doc, font: &FontVec, skip: Option<usize>) -> RgbaImage {
    let (w, h) = (doc.base.width(), doc.base.height());
    let Some(mut pm) = Pixmap::new(w.max(1), h.max(1)) else {
        return (*doc.base).clone();
    };
    // Premultiply alpha for tiny-skia.
    for (dst, src) in pm
        .data_mut()
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(doc.base.as_raw().as_chunks::<4>().0)
    {
        let a = src[3] as u32;
        if a == 255 {
            dst.copy_from_slice(src);
        } else {
            dst[0] = (src[0] as u32 * a / 255) as u8;
            dst[1] = (src[1] as u32 * a / 255) as u8;
            dst[2] = (src[2] as u32 * a / 255) as u8;
            dst[3] = a as u8;
        }
    }
    for (i, s) in doc.shapes.iter().enumerate() {
        if Some(i) != skip {
            draw_shape(&mut pm, s, font, Transform::identity());
        }
    }
    let mut data = pm.take();
    for px in data.as_chunks_mut::<4>().0 {
        let a = px[3] as u32;
        if a != 255 && a != 0 {
            px[0] = ((px[0] as u32 * 255 + a / 2) / a).min(255) as u8;
            px[1] = ((px[1] as u32 * 255 + a / 2) / a).min(255) as u8;
            px[2] = ((px[2] as u32 * 255 + a / 2) / a).min(255) as u8;
        }
    }
    RgbaImage::from_raw(w, h, data).unwrap_or_else(|| (*doc.base).clone())
}

/// Loads a font for text annotations: a bold system font if there is one.
pub fn load_font() -> (FontVec, Vec<u8>) {
    for c in crate::platform::ANNOTATION_FONTS {
        if let Ok(bytes) = std::fs::read(c)
            && let Ok(f) = FontVec::try_from_vec(bytes.clone())
        {
            return (f, bytes);
        }
    }
    let bytes = epaint_default_fonts::UBUNTU_LIGHT.to_vec();
    (
        FontVec::try_from_vec(bytes.clone()).expect("built-in font"),
        bytes,
    )
}

pub fn crop(doc: &Doc, r: Rect) -> Option<Doc> {
    let (w, h) = (doc.base.width() as f32, doc.base.height() as f32);
    let r = r.intersect(Rect::from_min_max(pos2(0.0, 0.0), pos2(w, h)));
    let (x, y) = (r.min.x.round() as u32, r.min.y.round() as u32);
    let (cw, ch) = (r.width().round() as u32, r.height().round() as u32);
    if cw < 2 || ch < 2 {
        return None;
    }
    let base = image::imageops::crop_imm(&*doc.base, x, y, cw, ch).to_image();
    let d = vec2(-(x as f32), -(y as f32));
    let shapes = doc
        .shapes
        .iter()
        .cloned()
        .map(|mut s| {
            s.translate(d);
            s
        })
        .collect();
    Some(Doc {
        base: Arc::new(base),
        shapes,
    })
}

pub fn resize(doc: &Doc, font: &FontVec, w: u32, h: u32) -> Doc {
    let flat = render(doc, font, None);
    let out = image::imageops::resize(
        &flat,
        w.max(1),
        h.max(1),
        image::imageops::FilterType::Triangle,
    );
    Doc {
        base: Arc::new(out),
        shapes: Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renders_all_shapes() {
        let (font, _) = load_font();
        let mut base = RgbaImage::new(600, 400);
        for (x, y, p) in base.enumerate_pixels_mut() {
            *p = image::Rgba([(x % 255) as u8, (y % 255) as u8, 180, 255]);
        }
        let st = Style {
            color: Color32::from_rgb(235, 51, 36),
            width: 4.0,
        };
        let doc = Doc {
            base: Arc::new(base),
            shapes: vec![
                Shape::Blur {
                    a: pos2(380.0, 20.0),
                    b: pos2(580.0, 140.0),
                },
                Shape::Arrow {
                    a: pos2(40.0, 40.0),
                    b: pos2(200.0, 120.0),
                    style: st,
                },
                Shape::Rect {
                    a: pos2(220.0, 30.0),
                    b: pos2(360.0, 120.0),
                    style: st,
                },
                Shape::Line {
                    a: pos2(40.0, 180.0),
                    b: pos2(200.0, 180.0),
                    style: st,
                },
                Shape::Ellipse {
                    a: pos2(220.0, 150.0),
                    b: pos2(360.0, 230.0),
                    style: st,
                },
                Shape::Pen {
                    pts: vec![
                        pos2(400.0, 200.0),
                        pos2(430.0, 170.0),
                        pos2(470.0, 230.0),
                        pos2(520.0, 180.0),
                    ],
                    style: st,
                },
                Shape::Text {
                    pos: pos2(40.0, 260.0),
                    text: "Hello there".into(),
                    style: st,
                },
                Shape::Callout {
                    tip: pos2(300.0, 300.0),
                    pos: pos2(400.0, 340.0),
                    text: "Look here\nsecond line".into(),
                    style: st,
                },
                Shape::Highlight {
                    pts: vec![pos2(30.0, 275.0), pos2(200.0, 275.0)],
                    style: Style {
                        color: Color32::from_rgb(255, 214, 0),
                        width: 4.0,
                    },
                },
                Shape::Step {
                    pos: pos2(560.0, 360.0),
                    n: 1,
                    style: st,
                },
                Shape::Step {
                    pos: pos2(500.0, 360.0),
                    n: 12,
                    style: Style {
                        color: Color32::from_rgb(255, 214, 0),
                        width: 4.0,
                    },
                },
            ],
        };
        let out = render(&doc, &font, None);
        assert_eq!(out.dimensions(), (600, 400));
        let _ = std::fs::create_dir_all("shots");
        out.save("shots/render-test.png").unwrap();
        let c = crop(
            &doc,
            Rect::from_min_max(pos2(10.0, 10.0), pos2(300.0, 200.0)),
        )
        .unwrap();
        assert_eq!(c.base.dimensions(), (290, 190));
    }

    /// Arrow, callout, line, rect, ellipse and pen all use the slider width.
    /// A highlighter on white paper shows its own colour, lightened, not a greyed one.
    #[test]
    fn highlighter_keeps_its_colour() {
        let (font, _) = load_font();
        let yellow = Style {
            color: Color32::from_rgb(255, 214, 0),
            width: 4.0,
        };
        let doc = Doc {
            base: Arc::new(RgbaImage::from_pixel(
                100,
                60,
                image::Rgba([255, 255, 255, 255]),
            )),
            shapes: vec![Shape::Highlight {
                pts: vec![pos2(10.0, 30.0), pos2(90.0, 30.0)],
                style: yellow,
            }],
        };
        let px = render(&doc, &font, None).get_pixel(50, 30).0;
        let a = HIGHLIGHT_ALPHA as f32 / 255.0;
        assert_eq!(px[0], 255, "{px:?}");
        assert!((px[2] as f32 - 255.0 * (1.0 - a)).abs() <= 2.0, "{px:?}");
    }

    #[test]
    fn same_stroke_width_for_all_shapes() {
        let (font, _) = load_font();
        for width in [1.0, 4.0, 12.0, 40.0] {
            let st = Style {
                color: Color32::BLACK,
                width,
            };
            let doc = Doc {
                base: Arc::new(RgbaImage::from_pixel(
                    400,
                    1000,
                    image::Rgba([255, 255, 255, 255]),
                )),
                shapes: vec![
                    Shape::Arrow {
                        a: pos2(20.0, 100.0),
                        b: pos2(380.0, 100.0),
                        style: st,
                    },
                    Shape::Callout {
                        tip: pos2(380.0, 250.0),
                        pos: pos2(20.0, 250.0),
                        text: String::new(),
                        style: st,
                    },
                    Shape::Line {
                        a: pos2(20.0, 400.0),
                        b: pos2(380.0, 400.0),
                        style: st,
                    },
                    Shape::Rect {
                        a: pos2(20.0, 500.0),
                        b: pos2(380.0, 600.0),
                        style: st,
                    },
                    Shape::Ellipse {
                        a: pos2(20.0, 700.0),
                        b: pos2(380.0, 900.0),
                        style: st,
                    },
                    Shape::Pen {
                        pts: vec![pos2(20.0, 950.0), pos2(200.0, 950.0), pos2(380.0, 950.0)],
                        style: st,
                    },
                ],
            };
            let out = render(&doc, &font, None);
            // Ink across one column, in pixels, around a given y.
            let ink = |y: f32| -> f32 {
                let (a, b) = ((y - 30.0) as u32, (y + 30.0) as u32);
                (a..b)
                    .map(|y| (255 - out.get_pixel(100, y)[0]) as f32 / 255.0)
                    .sum()
            };
            let ellipse_top = ink(700.0);
            for (name, got) in [
                ("arrow", ink(100.0)),
                ("callout", ink(250.0)),
                ("line", ink(400.0)),
                ("rect", ink(500.0)),
                ("pen", ink(950.0)),
            ] {
                assert!(
                    (got - width).abs() < 0.3,
                    "{name}: {got} px at width {width}"
                );
            }
            // The ellipse top is slightly curved at x=100, so allow a bit more.
            assert!(
                (ellipse_top - width).abs() < width * 0.15 + 0.3,
                "ellipse: {ellipse_top} px at width {width}"
            );
        }
    }

    #[test]
    fn resize_handles() {
        let st = Style {
            color: Color32::RED,
            width: 4.0,
        };
        let r = Shape::Rect {
            a: pos2(10.0, 10.0),
            b: pos2(50.0, 30.0),
            style: st,
        };
        let (font, _) = load_font();
        assert_eq!(r.geometry_points()[2], pos2(50.0, 30.0));
        assert_eq!(r.handle_at(pos2(9.0, 7.0), 3.0, &font, 0.0), Some(0));
        assert_eq!(r.handle_at(pos2(30.0, 20.0), 3.0, &font, 0.0), None);
        // Dragging the top-left corner keeps the bottom-right one fixed.
        let Shape::Rect { a, b, .. } = r.with_handle_moved(0, pos2(0.0, 0.0), false) else {
            panic!()
        };
        assert_eq!(
            rect_of(a, b),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(50.0, 30.0))
        );
        // Square keeps the longer side and the drag direction.
        let Shape::Ellipse { a, b, .. } = (Shape::Ellipse {
            a: pos2(10.0, 10.0),
            b: pos2(50.0, 30.0),
            style: st,
        })
        .with_handle_moved(2, pos2(70.0, 20.0), true) else {
            panic!()
        };
        assert_eq!(
            rect_of(a, b),
            Rect::from_min_max(pos2(10.0, 10.0), pos2(70.0, 70.0))
        );
        // Dragging past the fixed corner flips the rectangle.
        let Shape::Rect { a, b, .. } = r.with_handle_moved(2, pos2(0.0, 0.0), false) else {
            panic!()
        };
        assert_eq!(
            rect_of(a, b),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(10.0, 10.0))
        );
        let l = Shape::Arrow {
            a: pos2(0.0, 0.0),
            b: pos2(10.0, 0.0),
            style: st,
        };
        let Shape::Arrow { a, b, .. } = l.with_handle_moved(1, pos2(5.0, 5.0), true) else {
            panic!()
        };
        assert_eq!((a, b), (pos2(0.0, 0.0), pos2(5.0, 5.0)));
        let bl = Shape::Blur {
            a: pos2(10.0, 10.0),
            b: pos2(50.0, 30.0),
        };
        assert_eq!(bl.handle_points(&font, 2.0)[2], pos2(50.0, 30.0));
        assert_eq!(bl.handle_at(pos2(11.0, 9.0), 3.0, &font, 2.0), Some(0));
        let Shape::Blur { a, b } = bl.with_handle_moved(0, pos2(60.0, 50.0), false) else {
            panic!()
        };
        assert_eq!((a, b), (pos2(50.0, 30.0), pos2(60.0, 50.0)));
        let Shape::Blur { a, b } = bl.with_handle_moved(2, pos2(70.0, 20.0), true) else {
            panic!()
        };
        assert_eq!(
            rect_of(a, b),
            Rect::from_min_max(pos2(10.0, 10.0), pos2(70.0, 70.0))
        );
        assert!(
            Shape::Pen {
                pts: vec![],
                style: st
            }
            .handle_points(&font, 2.0)
            .is_empty()
        );
    }

    #[test]
    fn frame_and_handle_positions() {
        let (font, _) = load_font();
        let st = Style {
            color: Color32::RED,
            width: 10.0,
        };
        let (a, b) = (pos2(100.0, 100.0), pos2(200.0, 160.0));
        // Outer edge of the stroke plus the air, on every side.
        let want = Rect::from_min_max(pos2(93.0, 93.0), pos2(207.0, 167.0));
        for s in [
            Shape::Rect { a, b, style: st },
            Shape::Ellipse { a, b, style: st },
        ] {
            let f = s.frame(&font, 2.0);
            assert!(
                (f.min - want.min).length() < 0.05 && (f.max - want.max).length() < 0.05,
                "{f:?}"
            );
            assert_eq!(
                s.handle_points(&font, 2.0),
                [
                    f.left_top(),
                    f.right_top(),
                    f.right_bottom(),
                    f.left_bottom()
                ]
            );
        }
        for s in [
            Shape::Line { a, b, style: st },
            Shape::Arrow { a, b, style: st },
        ] {
            assert_eq!(s.handle_points(&font, 2.0), [a, b]);
        }
        assert_eq!(Shape::Blur { a, b }.frame(&font, 2.0), rect_of(a, b));
        // A highlighter ends flat: exactly from its first point to its last one.
        let h = Shape::Highlight {
            pts: vec![a, pos2(200.0, 100.0)],
            style: st,
        };
        assert_eq!(
            h.bounds(&font),
            Rect::from_min_max(pos2(100.0, 75.0), pos2(200.0, 125.0))
        );
        let dot = Shape::Highlight {
            pts: vec![a],
            style: st,
        };
        assert_eq!(
            dot.bounds(&font),
            Rect::from_center_size(a, Vec2::splat(50.0))
        );
    }

    #[test]
    fn a_stroke_grown_point_by_point_matches_the_final_picture() {
        let (font, _) = load_font();
        let color = Color32::from_rgba_unmultiplied(0, 0, 0, 120);
        // A wide turn, a sharp one and a way back over itself.
        let pts: Vec<Pos2> = (0..60)
            .map(|i| {
                pos2(
                    100.0 + i as f32 * 5.0,
                    150.0 + (i as f32 / 6.0).sin() * 60.0,
                )
            })
            .chain([pos2(200.0, 100.0), pos2(320.0, 230.0)])
            .collect();
        let view = Rect::from_min_size(Pos2::ZERO, vec2(500.0, 300.0));
        let style = Style { color, width: 8.0 };
        for scale in [1.0, 0.5] {
            for make in [
                |pts, style| Shape::Pen { pts, style },
                |pts, style| Shape::Highlight { pts, style },
            ] {
                let full = make(pts.clone(), style);
                let mut live = LiveStroke::new(&full, view, scale).unwrap();
                let [w, h] = live.size();
                let mut shown = vec![0u8; w * h];
                for n in 2..=pts.len() {
                    let s = make(pts[..n].to_vec(), style);
                    assert!(live.continues(&s, view, scale));
                    let (at, img) = live.add(&s).unwrap();
                    for (i, p) in img.pixels().iter().enumerate() {
                        shown[(at[1] + i / img.width()) * w + at[0] + i % img.width()] = p.a();
                    }
                }
                let (want, area) = patch(&full, &font, scale).unwrap();
                let shift = (area.min.to_vec2() - live.area().min.to_vec2()) * scale;
                let (dx, dy) = (shift.x.round() as usize, shift.y.round() as usize);
                let mut expected = vec![0u8; w * h];
                for (i, p) in want.pixels().iter().enumerate() {
                    let (x, y) = (dx + i % want.width(), dy + i / want.width());
                    if x < w && y < h {
                        expected[y * w + x] = p.a();
                    }
                }
                // Only soft edges may differ, where a segment was stroked twice.
                let off = shown
                    .iter()
                    .zip(&expected)
                    .filter(|(a, b)| a.abs_diff(**b) > 40)
                    .count();
                let ink = expected.iter().filter(|a| **a > 0).count();
                assert!(off * 200 <= ink, "{full:?} at {scale}: {off} of {ink}");
            }
        }
        // A moved end (Shift) starts over.
        let line = |end: f32| Shape::Highlight {
            pts: vec![pos2(10.0, 10.0), pos2(end, 10.0)],
            style,
        };
        let mut live = LiveStroke::new(&line(50.0), view, 1.0).unwrap();
        live.add(&line(50.0));
        assert!(!live.continues(&line(60.0), view, 1.0));
    }

    #[test]
    fn egui_size_factor_is_sane() {
        let (font, _) = load_font();
        let f = egui_size_factor(&font);
        assert!(f > 0.5 && f < 1.5, "{f}");
    }

    #[test]
    fn blur_blocks_grow_with_the_area_without_a_limit() {
        // (picture width, area width, area height, block)
        for (image_w, w, h, block) in [
            (1280, 400, 40, 16),
            (2560, 400, 40, 20),
            (3456, 400, 90, 43),
            (1280, 600, 400, 133),
            (3456, 3000, 1800, 600),
            (8000, 8000, 6000, 2000),
            (1280, 30, 500, 15),
        ] {
            assert_eq!(mosaic_block(image_w, w, h), block, "{image_w} {w}x{h}");
        }
        for short in 2..3000 {
            assert!(short / mosaic_block(2560, 4000, short) <= 3, "{short}");
        }
    }

    #[test]
    fn blur_removes_fine_detail_at_any_size() {
        let (font, _) = load_font();
        for (iw, ih, w, h) in [
            (600, 400, 90, 24),
            (1280, 800, 400, 40),
            (1280, 800, 700, 160),
            (2560, 1600, 900, 700),
            (3456, 2234, 3300, 2100),
        ] {
            // Stripes as fine as the strokes of letters that fill the area, both ways.
            let cell = (w.min(h) / 12).max(1);
            for upright in [true, false] {
                let base = Arc::new(RgbaImage::from_fn(iw, ih, |x, y| {
                    let v = if (if upright { x } else { y }) / cell % 2 == 0 {
                        0
                    } else {
                        255
                    };
                    image::Rgba([v, v, v, 255])
                }));
                let a = pos2(30.0, 20.0);
                let shapes = vec![Shape::Blur {
                    a,
                    b: a + vec2(w as f32, h as f32),
                }];
                let out = render(
                    &Doc {
                        base: base.clone(),
                        shapes,
                    },
                    &font,
                    None,
                );
                for (x, y, p) in out.enumerate_pixels() {
                    if (30..30 + w).contains(&x) && (20..20 + h).contains(&y) {
                        // Black and white before, nearly one grey now.
                        assert!((88..=168).contains(&p[0]), "{w}x{h} at {x},{y}: {}", p[0]);
                    } else {
                        assert_eq!(p, base.get_pixel(x, y), "outside, at {x},{y}");
                    }
                }
            }
        }
    }
}
