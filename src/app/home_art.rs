//! The pictures on the start window's four tiles, as in the design. egui cannot clip to
//! rounded corners or blur a shadow, so each picture is drawn with tiny-skia at the
//! screen's pixel size into a texture, once per size and look. All positions are the
//! design's, in a picture 198.5 wide and 122 high.

use super::*;
use tiny_skia::{
    FillRule, GradientStop, LineCap, LineJoin, LinearGradient, Mask, Paint, Path, PathBuilder,
    Pixmap, Point, RadialGradient, Shader, SpreadMode, Transform,
};

/// The size the pictures are designed in.
pub(super) const ART: Vec2 = vec2(198.5, 122.0);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum Art {
    Area,
    FullScreen,
    Window,
    Record,
}

type Rgba = [u8; 4];

const WHITE: Rgba = [255, 255, 255, 255];

/// `alpha` of the colour, from 0 to 1.
const fn a(r: u8, g: u8, b: u8, alpha: f32) -> Rgba {
    [r, g, b, (alpha * 255.0 + 0.5) as u8]
}

const fn hex(c: u32) -> Rgba {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8, 255]
}

/// A box in design coordinates.
#[derive(Clone, Copy)]
struct Box2 {
    x: f32,
    y: f32,
    w: f32,
    h: f32,
}

const fn bx(x: f32, y: f32, w: f32, h: f32) -> Box2 {
    Box2 { x, y, w, h }
}

impl Box2 {
    fn grow(self, by: f32) -> Self {
        bx(
            self.x - by,
            self.y - by,
            self.w + 2.0 * by,
            self.h + 2.0 * by,
        )
    }
}

/// Adds a rounded rectangle to `p`.
fn push_round(p: &mut PathBuilder, r: Box2, radius: f32) {
    let rad = radius.min(r.w / 2.0).min(r.h / 2.0).max(0.0);
    let (x0, y0, x1, y1) = (r.x, r.y, r.x + r.w, r.y + r.h);
    // How far a cubic's handles reach to make a quarter circle.
    let k = rad * (1.0 - 0.552_285);
    p.move_to(x0 + rad, y0);
    p.line_to(x1 - rad, y0);
    p.cubic_to(x1 - k, y0, x1, y0 + k, x1, y0 + rad);
    p.line_to(x1, y1 - rad);
    p.cubic_to(x1, y1 - k, x1 - k, y1, x1 - rad, y1);
    p.line_to(x0 + rad, y1);
    p.cubic_to(x0 + k, y1, x0, y1 - k, x0, y1 - rad);
    p.line_to(x0, y0 + rad);
    p.cubic_to(x0, y0 + k, x0 + k, y0, x0 + rad, y0);
    p.close();
}

fn round(r: Box2, radius: f32) -> Option<Path> {
    let mut p = PathBuilder::new();
    push_round(&mut p, r, radius);
    p.finish()
}

fn paint(c: Rgba) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color_rgba8(c[0], c[1], c[2], c[3]);
    p.anti_alias = true;
    p
}

struct Canvas {
    map: Pixmap,
    /// Pixels per design unit.
    s: f32,
}

impl Canvas {
    fn to_px(&self) -> Transform {
        Transform::from_scale(self.s, self.s)
    }

    fn mask(&self, path: &Path) -> Option<Mask> {
        let mut m = Mask::new(self.map.width(), self.map.height())?;
        m.fill_path(path, FillRule::Winding, true, self.to_px());
        Some(m)
    }

    fn path(&mut self, path: Option<Path>, c: Rgba, rule: FillRule, clip: Option<&Mask>) {
        if let Some(path) = path {
            let t = self.to_px();
            self.map.fill_path(&path, &paint(c), rule, t, clip);
        }
    }

    fn fill(&mut self, r: Box2, radius: f32, c: Rgba) {
        self.path(round(r, radius), c, FillRule::Winding, None);
    }

    fn fill_in(&mut self, r: Box2, radius: f32, c: Rgba, clip: Option<&Mask>) {
        self.path(round(r, radius), c, FillRule::Winding, clip);
    }

    fn circle(&mut self, x: f32, y: f32, radius: f32, c: Rgba) {
        self.path(
            PathBuilder::from_circle(x, y, radius),
            c,
            FillRule::Winding,
            None,
        );
    }

    /// The line a CSS `box-shadow: 0 0 0 <width>` draws around a box.
    fn ring(&mut self, r: Box2, radius: f32, width: f32, c: Rgba) {
        let mut p = PathBuilder::new();
        push_round(&mut p, r.grow(width), radius + width);
        push_round(&mut p, r, radius);
        self.path(p.finish(), c, FillRule::EvenOdd, None);
    }

    /// Darkens everything but the box.
    fn dim_around(&mut self, r: Box2, radius: f32, c: Rgba) {
        let mut p = PathBuilder::new();
        push_round(&mut p, bx(0.0, 0.0, ART.x, ART.y), 0.0);
        push_round(&mut p, r, radius);
        self.path(p.finish(), c, FillRule::EvenOdd, None);
    }

    /// A CSS drop shadow: the box moved down by `dy`, blurred by `blur`.
    fn shadow(&mut self, r: Box2, radius: f32, dy: f32, blur: f32, c: Rgba) {
        let Some(path) = round(bx(r.x, r.y + dy, r.w, r.h), radius) else {
            return;
        };
        let Some(mut m) = self.mask(&path) else {
            return;
        };
        let (w, h) = (m.width() as usize, m.height() as usize);
        // Three box blurs are close to the Gaussian a browser uses (sigma = blur / 2).
        let sigma = blur / 2.0 * self.s;
        let reach = ((sigma * sigma * 4.0 + 1.0).sqrt() / 2.0).round() as usize;
        for _ in 0..3 {
            box_blur(m.data_mut(), w, h, reach);
        }
        // Not under the box itself, which is drawn on top anyway.
        if let Some(all) = tiny_skia::Rect::from_xywh(0.0, 0.0, w as f32, h as f32) {
            self.map
                .fill_rect(all, &paint(c), Transform::identity(), Some(&m));
        }
    }

    /// Lines with round ends and joins, as SVG's `round`.
    fn lines(&mut self, lines: &[&[(f32, f32)]], width: f32, round_ends: bool, c: Rgba) {
        let mut p = PathBuilder::new();
        for l in lines {
            for (i, &(x, y)) in l.iter().enumerate() {
                if i == 0 {
                    p.move_to(x, y);
                } else {
                    p.line_to(x, y);
                }
            }
        }
        let (cap, join) = if round_ends {
            (LineCap::Round, LineJoin::Round)
        } else {
            (LineCap::Butt, LineJoin::Miter)
        };
        let stroke = tiny_skia::Stroke {
            width,
            line_cap: cap,
            line_join: join,
            ..Default::default()
        };
        if let Some(path) = p.finish() {
            let t = self.to_px();
            self.map.stroke_path(&path, &paint(c), &stroke, t, None);
        }
    }

    /// The design's wallpaper in `r`, scaled to cover it, `pos_y` of the overhang cut off
    /// at the top (CSS `background-size: cover; background-position: center <pos_y>`).
    fn wallpaper(&mut self, r: Box2, radius: f32, pos_y: f32) {
        let Some(clip) = round(r, radius).and_then(|p| self.mask(&p)) else {
            return;
        };
        let k = (r.w / WALL.0).max(r.h / WALL.1);
        let t = Transform::from_scale(k, k)
            .post_translate(
                r.x + (r.w - WALL.0 * k) / 2.0,
                r.y + (r.h - WALL.1 * k) * pos_y,
            )
            .post_scale(self.s, self.s);
        wallpaper(&mut self.map, t, &clip);
    }
}

/// One pass of a box blur, across and then down.
fn box_blur(data: &mut [u8], w: usize, h: usize, reach: usize) {
    if reach == 0 || w == 0 || h == 0 {
        return;
    }
    let width = 2 * reach + 1;
    let mut line = vec![0u8; w.max(h)];
    let mut pass = |data: &mut [u8], start: usize, step: usize, len: usize| {
        for i in 0..len {
            line[i] = data[start + i * step];
        }
        let mut sum: usize = line[..len.min(reach + 1)].iter().map(|&v| v as usize).sum();
        for i in 0..len {
            data[start + i * step] = (sum / width) as u8;
            if i + reach + 1 < len {
                sum += line[i + reach + 1] as usize;
            }
            if i >= reach {
                sum -= line[i - reach] as usize;
            }
        }
    };
    for y in 0..h {
        pass(data, y * w, 1, w);
    }
    for x in 0..w {
        pass(data, x, w, h);
    }
}

// ---------------------------------------------------------------- wallpaper

/// The size of the design's wallpaper.
const WALL: (f32, f32) = (2876.0, 1800.0);

/// One mountain range: its ridge from left to right (the design's picture at 2416 wide),
/// and its colour at the top and at the bottom.
struct Range {
    ridge: &'static [(f32, f32)],
    top: u32,
    bottom: u32,
    /// Light catches the slopes that fall to the right.
    lit: bool,
}

const RANGES: &[Range] = &[
    Range {
        ridge: &[
            (0.0, 462.0),
            (40.0, 468.0),
            (55.0, 490.0),
            (90.0, 490.0),
            (110.0, 505.0),
            (165.0, 524.0),
            (225.0, 507.0),
            (270.0, 525.0),
            (340.0, 585.0),
            (375.0, 585.0),
            (460.0, 680.0),
            (700.0, 800.0),
            (1500.0, 820.0),
            (2100.0, 790.0),
            (2200.0, 745.0),
            (2265.0, 762.0),
            (2330.0, 720.0),
            (2380.0, 720.0),
            (2416.0, 748.0),
        ],
        top: 0xb28cb0,
        bottom: 0xa9819f,
        lit: true,
    },
    Range {
        ridge: &[
            (0.0, 1000.0),
            (250.0, 830.0),
            (340.0, 745.0),
            (420.0, 690.0),
            (450.0, 678.0),
            (500.0, 630.0),
            (530.0, 582.0),
            (555.0, 580.0),
            (600.0, 525.0),
            (670.0, 572.0),
            (700.0, 590.0),
            (740.0, 565.0),
            (840.0, 578.0),
            (870.0, 566.0),
            (960.0, 615.0),
            (1000.0, 600.0),
            (1045.0, 567.0),
            (1100.0, 598.0),
            (1200.0, 600.0),
            (1285.0, 597.0),
            (1330.0, 572.0),
            (1400.0, 570.0),
            (1470.0, 570.0),
            (1515.0, 522.0),
            (1585.0, 510.0),
            (1620.0, 537.0),
            (1645.0, 530.0),
            (1740.0, 575.0),
            (1775.0, 620.0),
            (1860.0, 685.0),
            (1930.0, 678.0),
            (1985.0, 697.0),
            (2040.0, 668.0),
            (2140.0, 710.0),
            (2240.0, 790.0),
            (2350.0, 850.0),
            (2416.0, 860.0),
        ],
        top: 0x8c7192,
        bottom: 0x977798,
        lit: true,
    },
    Range {
        ridge: &[
            (0.0, 1000.0),
            (400.0, 810.0),
            (520.0, 815.0),
            (650.0, 870.0),
            (740.0, 830.0),
            (830.0, 775.0),
            (900.0, 710.0),
            (975.0, 640.0),
            (1050.0, 650.0),
            (1120.0, 597.0),
            (1190.0, 590.0),
            (1220.0, 600.0),
            (1300.0, 690.0),
            (1370.0, 800.0),
            (1400.0, 822.0),
            (1540.0, 855.0),
            (1580.0, 868.0),
            (1630.0, 848.0),
            (1740.0, 905.0),
            (1830.0, 915.0),
            (1930.0, 925.0),
            (1990.0, 912.0),
            (2120.0, 918.0),
            (2190.0, 860.0),
            (2330.0, 806.0),
            (2370.0, 835.0),
            (2416.0, 825.0),
        ],
        top: 0x71597d,
        bottom: 0x806787,
        lit: true,
    },
    Range {
        ridge: &[
            (0.0, 750.0),
            (60.0, 735.0),
            (90.0, 712.0),
            (130.0, 708.0),
            (220.0, 745.0),
            (300.0, 740.0),
            (380.0, 778.0),
            (440.0, 825.0),
            (500.0, 832.0),
            (565.0, 855.0),
            (600.0, 830.0),
            (640.0, 865.0),
            (740.0, 855.0),
            (830.0, 868.0),
            (890.0, 915.0),
            (975.0, 910.0),
            (1100.0, 990.0),
            (1180.0, 965.0),
            (1280.0, 1018.0),
            (1400.0, 992.0),
            (1500.0, 1045.0),
            (1620.0, 1025.0),
            (1750.0, 1030.0),
            (1850.0, 995.0),
            (1950.0, 988.0),
            (2100.0, 1050.0),
            (2200.0, 1045.0),
            (2340.0, 975.0),
            (2416.0, 940.0),
        ],
        top: 0x564764,
        bottom: 0x6b5878,
        lit: true,
    },
    Range {
        ridge: &[
            (0.0, 860.0),
            (45.0, 865.0),
            (140.0, 915.0),
            (250.0, 1000.0),
            (300.0, 1025.0),
            (410.0, 1010.0),
            (490.0, 1025.0),
            (600.0, 1075.0),
            (720.0, 1025.0),
            (830.0, 1048.0),
            (920.0, 1032.0),
            (1000.0, 1082.0),
            (1100.0, 1095.0),
            (1190.0, 1098.0),
            (1280.0, 1115.0),
            (1380.0, 1165.0),
            (1500.0, 1200.0),
            (1650.0, 1170.0),
            (1850.0, 1110.0),
            (2050.0, 1060.0),
            (2180.0, 1025.0),
            (2240.0, 990.0),
            (2416.0, 1008.0),
        ],
        top: 0x3f3857,
        bottom: 0x524463,
        lit: true,
    },
    Range {
        ridge: &[
            (0.0, 1128.0),
            (30.0, 1105.0),
            (90.0, 1100.0),
            (150.0, 1072.0),
            (250.0, 1108.0),
            (340.0, 1118.0),
            (450.0, 1075.0),
            (500.0, 1098.0),
            (600.0, 1080.0),
            (690.0, 1155.0),
            (790.0, 1248.0),
            (890.0, 1285.0),
            (975.0, 1335.0),
            (1100.0, 1360.0),
            (1300.0, 1345.0),
            (1420.0, 1280.0),
            (1560.0, 1170.0),
            (1660.0, 1135.0),
            (1805.0, 1078.0),
            (1900.0, 1100.0),
            (2060.0, 1055.0),
            (2110.0, 1068.0),
            (2230.0, 1048.0),
            (2340.0, 1080.0),
            (2416.0, 1100.0),
        ],
        top: 0x272642,
        bottom: 0x302c4a,
        lit: false,
    },
    Range {
        ridge: &[
            (0.0, 1475.0),
            (80.0, 1458.0),
            (130.0, 1490.0),
            (200.0, 1530.0),
            (460.0, 1530.0),
            (500.0, 1485.0),
            (620.0, 1440.0),
            (650.0, 1400.0),
            (740.0, 1365.0),
            (820.0, 1357.0),
            (900.0, 1398.0),
            (980.0, 1355.0),
            (1070.0, 1325.0),
            (1140.0, 1278.0),
            (1180.0, 1270.0),
            (1270.0, 1310.0),
            (1340.0, 1345.0),
            (1440.0, 1385.0),
            (1510.0, 1470.0),
            (1590.0, 1435.0),
            (1740.0, 1413.0),
            (1830.0, 1460.0),
            (1980.0, 1520.0),
            (2330.0, 1520.0),
            (2350.0, 1497.0),
            (2416.0, 1505.0),
        ],
        top: 0x10142f,
        bottom: 0x10142f,
        lit: false,
    },
];

fn color(c: u32, alpha: u8) -> tiny_skia::Color {
    let c = hex(c);
    tiny_skia::Color::from_rgba8(c[0], c[1], c[2], alpha)
}

fn down(from: f32, to: f32, stops: Vec<GradientStop>) -> Option<Shader<'static>> {
    LinearGradient::new(
        Point::from_xy(0.0, from),
        Point::from_xy(0.0, to),
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    )
}

/// Sky, glow and mountains in the wallpaper's own coordinates, put in place by `t`.
fn wallpaper(map: &mut Pixmap, t: Transform, clip: &Mask) {
    let Some(all) = round(bx(-8.0, -8.0, WALL.0 + 16.0, WALL.1 + 16.0), 0.0) else {
        return;
    };
    let mut p = Paint {
        anti_alias: true,
        ..Default::default()
    };
    let sky = [
        (0.0, 0x1a2655),
        (0.2, 0x313f76),
        (0.44, 0x4a5796),
        (0.62, 0x7d6ea2),
        (0.8, 0xb188ac),
        (1.0, 0xb98daf),
    ];
    if let Some(s) = down(
        0.0,
        960.0,
        sky.iter()
            .map(|&(at, c)| GradientStop::new(at, color(c, 255)))
            .collect(),
    ) {
        p.shader = s;
        map.fill_path(&all, &p, FillRule::Winding, t, Some(clip));
    }
    let glow = vec![
        GradientStop::new(0.0, color(0xc99ab0, 120)),
        GradientStop::new(1.0, color(0xc99ab0, 0)),
    ];
    let at = Point::from_xy(1800.0, 780.0);
    if let Some(s) =
        RadialGradient::new(at, at, 900.0, glow, SpreadMode::Pad, Transform::identity())
    {
        p.shader = s;
        map.fill_path(&all, &p, FillRule::Winding, t, Some(clip));
    }
    // The ridges are noted at 2416 wide.
    let k = WALL.0 / 2416.0;
    for range in RANGES {
        let mut path = PathBuilder::new();
        path.move_to(-20.0, WALL.1 + 40.0);
        path.line_to(-20.0, range.ridge[0].1 * k);
        let mut highest = WALL.1;
        for &(x, y) in range.ridge {
            path.line_to(x * k, y * k);
            highest = highest.min(y * k);
        }
        path.line_to(WALL.0 + 20.0, range.ridge[range.ridge.len() - 1].1 * k);
        path.line_to(WALL.0 + 20.0, WALL.1 + 40.0);
        path.close();
        let Some(path) = path.finish() else { continue };
        let stops = vec![
            GradientStop::new(0.0, color(range.top, 255)),
            GradientStop::new(1.0, color(range.bottom, 255)),
        ];
        let Some(s) = down(highest, highest + 420.0, stops) else {
            continue;
        };
        p.shader = s;
        map.fill_path(&path, &p, FillRule::Winding, t, Some(clip));
        if !range.lit {
            continue;
        }
        for pair in range.ridge.windows(2) {
            let ([x0, y0], [x1, y1]) = (
                [pair[0].0 * k, pair[0].1 * k],
                [pair[1].0 * k, pair[1].1 * k],
            );
            if y1 <= y0 + 8.0 {
                continue;
            }
            // Fading layers, so the light has no hard edge.
            for (reach, alpha) in [(60.0, 22), (110.0, 16), (170.0, 10)] {
                let mut q = PathBuilder::new();
                q.move_to(x0, y0 + 3.0);
                q.line_to(x1, y1 + 3.0);
                q.line_to(x1 + reach * 0.45, y1 + reach);
                q.line_to(x0 + reach * 0.45, y0 + reach);
                q.close();
                if let Some(q) = q.finish() {
                    map.fill_path(
                        &q,
                        &paint([255, 222, 214, alpha]),
                        FillRule::Winding,
                        t,
                        Some(clip),
                    );
                }
            }
        }
    }
}

// ---------------------------------------------------------------- the four pictures

/// A small white window: a title bar, with the three buttons if `lights`, and two lines.
struct Mini {
    r: Box2,
    radius: f32,
    lights: bool,
    /// Height and top left corner of the lines, their widths and their colours.
    line_h: f32,
    first: (f32, f32, f32),
    gap: f32,
    second_w: f32,
    ink: (u32, u32),
    drop: (f32, f32, f32),
}

/// The window of the area and video pictures.
const PLAIN: Mini = Mini {
    r: bx(62.0, 24.0, 92.0, 64.0),
    radius: 7.0,
    lights: false,
    line_h: 5.0,
    first: (10.0, 10.0, 44.0),
    gap: 6.0,
    second_w: 62.0,
    ink: (0xc9ced6, 0xdfe2e7),
    drop: (6.0, 16.0, 0.35),
};

/// A window with the three buttons; its lines are 45% and 65% of its width.
const fn lit_window(r: Box2) -> Mini {
    Mini {
        r,
        radius: 6.0,
        lights: true,
        line_h: 4.0,
        first: (8.0, 8.0, r.w * 0.45),
        gap: 5.0,
        second_w: r.w * 0.65,
        ink: (0xc3c9d3, 0xdfe2e7),
        drop: (6.0, 16.0, 0.35),
    }
}

impl Canvas {
    fn mini(&mut self, m: &Mini) {
        let r = m.r;
        self.shadow(r, m.radius, m.drop.0, m.drop.1, a(0, 0, 0, m.drop.2));
        self.fill(r, m.radius, WHITE);
        let Some(clip) = round(r, m.radius).and_then(|p| self.mask(&p)) else {
            return;
        };
        self.fill_in(bx(r.x, r.y, r.w, 11.0), 0.0, hex(0xe6e8ec), Some(&clip));
        if m.lights {
            for (i, c) in [0xff5f57, 0xfebc2e, 0x28c840].into_iter().enumerate() {
                self.circle(r.x + 7.0 + i as f32 * 6.5, r.y + 5.5, 2.0, hex(c));
            }
        }
        let (left, top, w) = m.first;
        let y = r.y + 11.0 + top;
        self.fill(bx(r.x + left, y, w, m.line_h), m.line_h / 2.0, hex(m.ink.0));
        self.fill(
            bx(r.x + left, y + m.line_h + m.gap, m.second_w, m.line_h),
            m.line_h / 2.0,
            hex(m.ink.1),
        );
    }

    fn area(&mut self) {
        self.wallpaper(bx(0.0, 0.0, ART.x, ART.y), 0.0, 0.7);
        self.mini(&PLAIN);
        let chosen = bx(88.0, 44.0, 84.0, 56.0);
        self.dim_around(chosen, 0.0, a(8, 10, 30, 0.55));
        self.ring(chosen, 0.0, 1.5, WHITE);
        let cross: [&[(f32, f32)]; 2] = [
            &[(172.0, 90.0), (172.0, 110.0)],
            &[(162.0, 100.0), (182.0, 100.0)],
        ];
        self.lines(&cross, 3.5, false, hex(0x0b1030));
        self.lines(&cross, 1.5, false, WHITE);
    }

    fn full_screen(&mut self, dark: bool) {
        self.fill(
            bx(0.0, 0.0, ART.x, ART.y),
            0.0,
            hex(if dark { 0x3b4154 } else { 0xd5dbe8 }),
        );
        // The foot of the screen.
        self.fill(bx(88.0, 102.0, 24.0, 10.0), 0.0, hex(0xa5adbd));
        self.fill(bx(74.0, 110.0, 52.0, 4.0), 2.0, hex(0x8e97a9));
        self.fill(bx(24.0, 9.0, 152.0, 95.0), 9.0, hex(0x17181c));
        let screen = bx(28.0, 13.0, 144.0, 87.0);
        self.wallpaper(screen, 5.0, 0.6);
        let Some(clip) = round(screen, 5.0).and_then(|p| self.mask(&p)) else {
            return;
        };
        // Menu bar, a window, the dock.
        self.fill_in(
            bx(screen.x, screen.y, screen.w, 7.0),
            0.0,
            a(10, 14, 40, 0.5),
            Some(&clip),
        );
        self.mini(&lit_window(bx(
            screen.x + 42.0,
            screen.y + 19.0,
            60.0,
            40.0,
        )));
        let dock = bx(
            screen.x + 47.0,
            screen.y + screen.h - 5.0 - 11.0,
            50.0,
            11.0,
        );
        self.fill(dock, 4.0, a(255, 255, 255, 0.6));
        for (i, c) in [0x2f7bf6, 0x34c759, 0xff9500, 0xff5a4f, 0xaf52de]
            .into_iter()
            .enumerate()
        {
            self.fill(
                bx(dock.x + 4.0 + i as f32 * 9.0, dock.y + 2.5, 6.0, 6.0),
                2.0,
                hex(c),
            );
        }
        // Viewfinder corners, 134 by 77 at (5, 5) in the screen.
        let (x, y) = (screen.x + 5.0, screen.y + 5.0);
        self.lines(
            &[
                &[(x + 1.5, y + 15.0), (x + 1.5, y + 1.5), (x + 15.0, y + 1.5)],
                &[
                    (x + 119.0, y + 1.5),
                    (x + 132.5, y + 1.5),
                    (x + 132.5, y + 15.0),
                ],
                &[
                    (x + 132.5, y + 62.0),
                    (x + 132.5, y + 75.5),
                    (x + 119.0, y + 75.5),
                ],
                &[
                    (x + 15.0, y + 75.5),
                    (x + 1.5, y + 75.5),
                    (x + 1.5, y + 62.0),
                ],
            ],
            3.0,
            true,
            WHITE,
        );
    }

    fn window_tile(&mut self) {
        self.wallpaper(bx(0.0, 0.0, ART.x, ART.y), 0.0, 0.7);
        self.mini(&lit_window(bx(10.0, 10.0, 80.0, 56.0)));
        self.mini(&lit_window(bx(120.0, 50.0, 74.0, 58.0)));
        self.fill(bx(0.0, 0.0, ART.x, ART.y), 0.0, a(8, 10, 30, 0.66));
        let chosen = bx(54.0, 29.0, 96.0, 66.0);
        self.mini(&Mini {
            drop: (8.0, 22.0, 0.5),
            ..lit_window(chosen)
        });
        self.fill(chosen, 6.0, a(47, 98, 228, 0.26));
        let (x, y) = (46.0, 21.0);
        self.lines(
            &[
                &[(x + 1.5, y + 18.0), (x + 1.5, y + 1.5), (x + 18.0, y + 1.5)],
                &[
                    (x + 94.0, y + 1.5),
                    (x + 110.5, y + 1.5),
                    (x + 110.5, y + 18.0),
                ],
                &[
                    (x + 110.5, y + 64.0),
                    (x + 110.5, y + 80.5),
                    (x + 94.0, y + 80.5),
                ],
                &[
                    (x + 18.0, y + 80.5),
                    (x + 1.5, y + 80.5),
                    (x + 1.5, y + 64.0),
                ],
            ],
            3.0,
            true,
            WHITE,
        );
    }

    fn record(&mut self) {
        self.wallpaper(bx(0.0, 0.0, ART.x, ART.y), 0.0, 0.7);
        self.mini(&PLAIN);
        let area = bx(30.0, 14.0, 154.0, 94.0);
        self.dim_around(area, 2.0, a(8, 10, 30, 0.4));
        self.ring(area, 2.0, 2.5, hex(0xff3b30));
        let dot = bx(92.0, 46.0, 30.0, 30.0);
        self.shadow(dot, 15.0, 4.0, 12.0, a(0, 0, 0, 0.4));
        self.ring(dot, 15.0, 3.0, a(255, 255, 255, 0.95));
        self.circle(107.0, 61.0, 15.0, hex(0xe0261c));
    }
}

/// The picture `art`, `width` pixels wide, with corners of the design's radius.
pub(super) fn draw(art: Art, width: u32, dark: bool) -> ColorImage {
    let s = width as f32 / ART.x;
    let height = (ART.y * s).round().max(1.0) as u32;
    let empty = || {
        ColorImage::filled(
            [width.max(1) as usize, height as usize],
            Color32::TRANSPARENT,
        )
    };
    let Some(map) = Pixmap::new(width, height) else {
        return empty();
    };
    let mut c = Canvas { map, s };
    match art {
        Art::Area => c.area(),
        Art::FullScreen => c.full_screen(dark),
        Art::Window => c.window_tile(),
        Art::Record => c.record(),
    }
    if let Some(corners) =
        round(bx(0.0, 0.0, ART.x, height as f32 / s), 14.0).and_then(|p| c.mask(&p))
    {
        c.map.apply_mask(&corners);
    }
    let pixels = c
        .map
        .pixels()
        .iter()
        .map(|q| Color32::from_rgba_premultiplied(q.red(), q.green(), q.blue(), q.alpha()))
        .collect();
    ColorImage::new([width as usize, height as usize], pixels)
}
