//! The new design's icons: the design's SVG paths, drawn with tiny-skia at the screen's
//! pixel size into white textures that are tinted when painted. So they stay crisp on every
//! scale, with the round caps and joins egui's own strokes do not have.

use super::*;
use std::collections::HashMap;
use tiny_skia::{FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, Transform};

#[derive(Clone, Copy)]
pub(crate) struct Glyph {
    /// The `d` of an SVG path.
    pub d: &'static str,
    /// Side of the square view box the path is drawn in.
    pub view: f32,
    /// Size on screen in points.
    pub size: f32,
    /// Line width in view box units; `None` fills the path.
    pub stroke: Option<f32>,
}

impl Glyph {
    /// A path drawn as a line of `width` view box units.
    pub const fn line(d: &'static str, view: f32, size: f32, width: f32) -> Self {
        Self {
            d,
            view,
            size,
            stroke: Some(width),
        }
    }

    /// A filled path.
    pub const fn filled(d: &'static str, view: f32, size: f32) -> Self {
        Self {
            d,
            view,
            size,
            stroke: None,
        }
    }

    /// The same icon in another size on screen; the line grows with it.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    pub const fn sized(self, size: f32) -> Self {
        Self { size, ..self }
    }
}

/// The textures made so far, by path, pixel size and line width.
#[derive(Default)]
pub(super) struct Icons(HashMap<(usize, u32, Option<u32>), TextureHandle>);

impl Icons {
    /// Paints `g` in `color`, centred on `center`.
    pub fn paint(&mut self, p: &egui::Painter, center: Pos2, g: &Glyph, color: Color32) {
        let ppp = p.ctx().pixels_per_point();
        let px = (g.size * ppp).round().max(1.0) as u32;
        let tex = self
            .0
            .entry((g.d.as_ptr() as usize, px, g.stroke.map(f32::to_bits)))
            .or_insert_with(|| {
                let name = format!("icon-{px}-{}", g.d);
                p.ctx()
                    .load_texture(name, raster(g, px), TextureOptions::LINEAR)
            });
        // On whole pixels, so the lines are not smeared.
        let size = Vec2::splat(px as f32 / ppp);
        let min = center - size / 2.0;
        let min = pos2((min.x * ppp).round() / ppp, (min.y * ppp).round() / ppp);
        p.image(
            tex.id(),
            Rect::from_min_size(min, size),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            color,
        );
    }
}

fn raster(g: &Glyph, px: u32) -> ColorImage {
    let empty = || ColorImage::filled([px as usize, px as usize], Color32::TRANSPARENT);
    let (Some(mut map), Some(path)) = (Pixmap::new(px, px), parse(g.d)) else {
        return empty();
    };
    let mut paint = Paint::default();
    paint.set_color_rgba8(255, 255, 255, 255);
    paint.anti_alias = true;
    let scale = px as f32 / g.view;
    let to_px = Transform::from_scale(scale, scale);
    match g.stroke {
        Some(width) => {
            let stroke = tiny_skia::Stroke {
                width,
                line_cap: LineCap::Round,
                line_join: LineJoin::Round,
                ..Default::default()
            };
            map.stroke_path(&path, &paint, &stroke, to_px, None);
        }
        None => map.fill_path(&path, &paint, FillRule::Winding, to_px, None),
    }
    let pixels = map
        .pixels()
        .iter()
        .map(|q| Color32::from_white_alpha(q.alpha()))
        .collect();
    ColorImage::new([px as usize, px as usize], pixels)
}

/// Reads the numbers of a path; SVG allows them to run into each other ("8-3.4.6").
struct Scan<'a> {
    s: &'a [u8],
    at: usize,
}

impl Scan<'_> {
    fn skip(&mut self) {
        while self
            .s
            .get(self.at)
            .is_some_and(|c| c.is_ascii_whitespace() || *c == b',')
        {
            self.at += 1;
        }
    }

    fn command(&mut self) -> Option<u8> {
        self.skip();
        let c = *self.s.get(self.at).filter(|c| c.is_ascii_alphabetic())?;
        self.at += 1;
        Some(c)
    }

    fn number(&mut self) -> Option<f32> {
        self.skip();
        let start = self.at;
        let mut dot = false;
        if matches!(self.s.get(self.at), Some(b'-' | b'+')) {
            self.at += 1;
        }
        while let Some(&c) = self.s.get(self.at) {
            if c == b'.' && !dot {
                dot = true;
            } else if !c.is_ascii_digit() {
                break;
            }
            self.at += 1;
        }
        std::str::from_utf8(&self.s[start..self.at])
            .ok()?
            .parse()
            .ok()
    }
}

/// The part of SVG's path syntax the design uses: M L H V C S A Z, absolute and relative.
fn parse(d: &str) -> Option<tiny_skia::Path> {
    let mut s = Scan {
        s: d.as_bytes(),
        at: 0,
    };
    let mut b = PathBuilder::new();
    let (mut at, mut start) = (pos2(0.0, 0.0), pos2(0.0, 0.0));
    let mut cmd = 0u8;
    // The last curve's second control point, which "S" mirrors.
    let mut smooth: Option<Pos2> = None;
    loop {
        if let Some(c) = s.command() {
            cmd = c;
        } else if s.at >= s.s.len() {
            break;
        }
        let rel = cmd.is_ascii_lowercase();
        let base = if rel { at.to_vec2() } else { Vec2::ZERO };
        let point = |s: &mut Scan| Some(pos2(s.number()?, s.number()?) + base);
        let mirrored = smooth.take();
        match cmd.to_ascii_uppercase() {
            b'M' => {
                at = point(&mut s)?;
                start = at;
                b.move_to(at.x, at.y);
                // Further pairs are lines.
                cmd = if rel { b'l' } else { b'L' };
            }
            b'L' => {
                at = point(&mut s)?;
                b.line_to(at.x, at.y);
            }
            b'H' => {
                at.x = s.number()? + base.x;
                b.line_to(at.x, at.y);
            }
            b'V' => {
                at.y = s.number()? + base.y;
                b.line_to(at.x, at.y);
            }
            curve @ (b'C' | b'S') => {
                let c1 = match curve {
                    b'C' => point(&mut s)?,
                    _ => mirrored.map_or(at, |c| at + (at - c)),
                };
                let c2 = point(&mut s)?;
                at = point(&mut s)?;
                b.cubic_to(c1.x, c1.y, c2.x, c2.y, at.x, at.y);
                smooth = Some(c2);
            }
            b'A' => {
                let r = vec2(s.number()?, s.number()?);
                let turn = s.number()?.to_radians();
                let large = s.number()? != 0.0;
                let sweep = s.number()? != 0.0;
                let to = point(&mut s)?;
                arc(&mut b, at, to, r, turn, large, sweep);
                at = to;
            }
            b'Z' => {
                b.close();
                at = start;
                cmd = 0;
            }
            _ => return None,
        }
    }
    b.finish()
}

/// An SVG arc as cubic curves (the conversion from the SVG specification, appendix B.2.4).
fn arc(b: &mut PathBuilder, from: Pos2, to: Pos2, r: Vec2, turn: f32, large: bool, sweep: bool) {
    let (mut rx, mut ry) = (r.x.abs(), r.y.abs());
    if rx == 0.0 || ry == 0.0 || from == to {
        b.line_to(to.x, to.y);
        return;
    }
    let (sin, cos) = turn.sin_cos();
    let half = (from - to) / 2.0;
    let p = vec2(cos * half.x + sin * half.y, -sin * half.x + cos * half.y);
    // Radii too small to reach are scaled up.
    let l = (p.x / rx).powi(2) + (p.y / ry).powi(2);
    if l > 1.0 {
        rx *= l.sqrt();
        ry *= l.sqrt();
    }
    let num = (rx * ry).powi(2) - (rx * p.y).powi(2) - (ry * p.x).powi(2);
    let den = (rx * p.y).powi(2) + (ry * p.x).powi(2);
    let mut k = (num / den).max(0.0).sqrt();
    if large == sweep {
        k = -k;
    }
    let cp = vec2(k * rx * p.y / ry, -k * ry * p.x / rx);
    let mid = from + (to - from) / 2.0;
    let c = mid + vec2(cos * cp.x - sin * cp.y, sin * cp.x + cos * cp.y);
    let angle = |v: Vec2| v.y.atan2(v.x);
    let a0 = angle(vec2((p.x - cp.x) / rx, (p.y - cp.y) / ry));
    let a1 = angle(vec2((-p.x - cp.x) / rx, (-p.y - cp.y) / ry));
    let mut d = a1 - a0;
    if sweep && d < 0.0 {
        d += std::f32::consts::TAU;
    } else if !sweep && d > 0.0 {
        d -= std::f32::consts::TAU;
    }
    // The slack keeps a half turn that rounds to a hair more at two quarters.
    let n = (d.abs() / std::f32::consts::FRAC_PI_2 - 0.001)
        .ceil()
        .max(1.0) as usize;
    let step = d / n as f32;
    let h = 4.0 / 3.0 * (step / 4.0).tan();
    let on = |a: f32| {
        c + vec2(
            cos * rx * a.cos() - sin * ry * a.sin(),
            sin * rx * a.cos() + cos * ry * a.sin(),
        )
    };
    let tangent = |a: f32| {
        vec2(
            -cos * rx * a.sin() - sin * ry * a.cos(),
            -sin * rx * a.sin() + cos * ry * a.cos(),
        )
    };
    for i in 0..n {
        let (s0, s1) = (a0 + step * i as f32, a0 + step * (i + 1) as f32);
        let (c1, c2, end) = (on(s0) + tangent(s0) * h, on(s1) - tangent(s1) * h, on(s1));
        b.cubic_to(c1.x, c1.y, c2.x, c2.y, end.x, end.y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compact_numbers_and_arcs_parse() {
        let path = parse("M4 16l.8-3.400L13.600 3.800a1.400 1.400 0 0 1 2 0H4v-2z").unwrap();
        let b = path.bounds();
        assert!(
            (b.left() - 4.0).abs() < 0.01 && b.right() >= 15.5 && b.bottom() <= 16.01,
            "{b:?}"
        );
    }

    #[test]
    fn every_icon_of_the_editor_parses() {
        for d in [
            "M10 4.5c4 0 7 2.4 7 5.5s-3 5.5-7 5.5-7-2.4-7-5.5 3-5.5 7-5.5z",
            "M10 3.2a6.8 6.8 0 1 0 0 13.6 6.8 6.8 0 0 0 0-13.6zM8.5 8.2 10.3 7v6",
        ] {
            assert!(parse(d).is_some(), "{d}");
        }
        let oval = parse("M10 4.5c4 0 7 2.4 7 5.5s-3 5.5-7 5.5-7-2.4-7-5.5 3-5.5 7-5.5z")
            .unwrap()
            .bounds();
        assert!(
            (oval.width() - 14.0).abs() < 0.01 && (oval.height() - 11.0).abs() < 0.01,
            "{oval:?}"
        );
    }

    #[test]
    fn a_circle_of_two_arcs_is_round() {
        let b = parse("M2.3 10a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0-3.4 0z")
            .unwrap()
            .bounds();
        assert!(
            (b.width() - 3.4).abs() < 0.05 && (b.height() - 3.4).abs() < 0.05,
            "{b:?}"
        );
    }
}
