//! What the overlay shows over the frozen picture: the area and its handles, the crosshair and
//! the loupe, the size and full-screen buttons, the record panel and the hint at the bottom.
//! On Linux also the window under the mouse, for "Capture Window". The drags that change the area are handled by `capture::overlay`, before this.

use super::*;
use crate::app::widgets::{self, Glyph, begin_style, end_style, font};
use egui::epaint::{Mesh, RectShape};

/// The dim around the area, rgba(6, 8, 24, 0.5).
const DIM: Color32 = Color32::from_rgba_premultiplied(3, 4, 12, 128);

const FULL_SCREEN: Glyph = Glyph::line(
    "M11.500 4H16v4.500M16 4l-5 5M8.500 16H4v-4.500M4 16l5-5",
    20.0,
    17.0,
    1.6,
);

/// The loupe: 77 points across, 11 x 11 pixels at 7 points each inside a white ring.
const LOUPE: f32 = 77.0;
const CELL: f32 = 7.0;
const PIXELS: u32 = 11;
/// The card under the loupe.
const CARD_GAP: f32 = 8.0;
const CARD_HEIGHT: f32 = 38.0;
/// How far above the lower edge of the screen the hint of a recording's area goes.
const AREA_HINT_BOTTOM: f32 = 10.0;

/// Everything the overlay of one screen is drawn from. Areas and points are global, as in
/// `Select`; `offset` is where the window's top-left is.
pub(in crate::app::capture) struct Overlay<'a> {
    /// The screen's index, to tell the widgets of the screens apart.
    pub si: usize,
    pub rect: &'a mut Option<Rect>,
    pub before_full: &'a mut Option<Rect>,
    /// Whether the panel shows the options.
    pub options_open: &'a mut bool,
    pub settings: &'a mut Settings,
    pub devices: &'a Arc<Mutex<Option<Devices>>>,
    pub has_ff: bool,
    /// Whether a changed option is written to the settings file.
    pub save: bool,
    pub drag: Option<SelDrag>,
    /// Choosing the area of a screenshot, not of a recording.
    pub shot: bool,
    /// Linux "Capture Window": a click takes a window, so there is no crosshair and no loupe.
    pub windows: bool,
    /// The window under the mouse, cut to this screen.
    pub window: Option<Rect>,
    pub bounds: Rect,
    pub offset: Vec2,
    /// Pixels per point of the screen, for the size of a recording.
    pub scale: f32,
    pub grid: PixelGrid,
    pub img: &'a ColorImage,
    pub tex: Option<&'a TextureHandle>,
    /// This screen holds the middle of the area: it gets the buttons.
    pub has_area: bool,
    pub has_mouse: bool,
    /// The whole screen with the mouse, what Enter takes without an area.
    pub mouse_screen: Rect,
    /// The pointer as this window knows it, the one followed during a drag, and the real one.
    pub local_mouse: Option<Pos2>,
    pub drag_mouse: Option<Pos2>,
    pub real_mouse: Option<Pos2>,
    /// The area of the screenshot, if the button was just let go.
    pub shot_taken: Option<Rect>,
}

pub(in crate::app::capture) fn overlay(
    ui: &mut Ui,
    painter: &egui::Painter,
    o: Overlay,
) -> SelectOut {
    let ctx = ui.ctx().clone();
    let look = begin_style(ui, true);
    // As it was before this frame: a key press acts on what was there when it was made.
    let menu_open = egui::Popup::is_any_open(&ctx);
    let button_focused = ctx.memory(|m| m.focused().is_some());
    let full = ui.max_rect();
    let offset = o.offset;
    let to_local = |r: Rect| r.translate(-offset);
    let screen_rect = to_local(o.bounds);
    let buttons = !o.shot && o.drag.is_none() && o.has_area;
    let mut out = SelectOut::None;

    let mouse = match o.drag.is_some() {
        true => o.drag_mouse.or(o.local_mouse),
        false => o.local_mouse,
    }
    .filter(|p| o.bounds.contains(*p))
    // A window the mouse just left does not always hear of it (macOS, GNOME): its last position
    // stays, and so would the crosshair and the loupe. The real mouse decides, and where there
    // is none (Linux) the screen with the pointer.
    .filter(|_| {
        o.drag.is_some()
            || o.real_mouse
                .map_or(!cfg!(target_os = "linux") || o.has_mouse, |m| {
                    o.bounds.contains(m)
                })
    });

    // The record panel, and the size pill with the full screen button: laid out before anything
    // is drawn, as the hint keeps clear of them.
    let number = font(13.0, 600);
    // Linux records one screen: the area stays on the one it is on.
    let drag = match cfg!(target_os = "linux") {
        true => "Drag to move or resize",
        false => "Drag to move or resize, also onto another screen",
    };
    let area_parts = [drag, "Enter: record", "Esc: cancel"];
    let area_dim = Color32::from_rgb(0xdf, 0xe1, 0xe7);
    let layout = o.rect.filter(|_| buttons).map(|r| {
        let lr = to_local(r);
        let panel_rect = panel::place(lr, full, panel::height(*o.options_open, o.has_ff));
        let size = format!(
            "{} × {}",
            (r.width() * o.scale).round(),
            (r.height() * o.scale).round()
        );
        let pill_w = digits_width(painter, &size, &number) + 26.0;
        let hint_width = hint_text(painter, &area_parts, area_dim).1;
        let group = size_group(lr, full, panel_rect, hint_width, pill_w + 8.0 + 32.0);
        (r, panel_rect, size, pill_w, group)
    });

    // The window that a click takes, else the area.
    let area = o.window.or(*o.rect);
    // Dim everything outside it, but only on the screen with the mouse or the area.
    let gray = match area {
        Some(r) => r.intersect(o.bounds).is_positive() || (o.drag.is_none() && o.has_mouse),
        None => o.has_mouse,
    };
    match area {
        Some(r) => {
            let lr = to_local(r);
            if gray {
                dim_around(painter, full, lr);
            }
            // Before the frame: where the hint has no free place, the handles stay on top.
            if let Some((_, panel_rect, .., group)) = &layout {
                hint(
                    painter,
                    full,
                    AREA_HINT_BOTTOM,
                    &area_parts,
                    area_dim,
                    Some((lr, true)),
                    &[*panel_rect, *group],
                );
            }
            if o.shot {
                // One pixel wide, on the outer pixels of the area: the last row and column are
                // the ones the crosshair runs through.
                painter.rect_stroke(
                    lr,
                    0.0,
                    Stroke::new(1.0 / o.grid.scale, Color32::WHITE),
                    StrokeKind::Inside,
                );
            } else {
                painter.rect_stroke(
                    lr,
                    0.0,
                    Stroke::new(1.5, Color32::WHITE),
                    StrokeKind::Outside,
                );
                handles(painter, lr);
            }
        }
        None if gray => {
            painter.rect_filled(full, 0.0, DIM);
        }
        None => {}
    }

    // The record panel and the buttons, at the top right of the area where that is free.
    let mut over_ui = false;
    if let Some((r, panel_rect, size, pill_w, group)) = layout {
        let pill = Rect::from_min_size(group.min, vec2(pill_w, 32.0));
        glass(painter, pill, 16.0, true);
        digits(
            painter,
            pos2(pill.min.x + 13.0, pill.center().y),
            &size,
            &number,
            Color32::WHITE,
        );
        let button = Rect::from_min_size(pos2(pill.max.x + 8.0, pill.min.y), vec2(32.0, 32.0));
        let resp = widgets::control(ui, Id::new(("fullscreen_btn", o.si)), button, true);
        let is_full =
            (r.min - o.bounds.min).length() < 1.0 && (r.max - o.bounds.max).length() < 1.0;
        glass(painter, button, 16.0, true);
        if is_full {
            painter.rect_filled(button, 16.0, widgets::ACCENT);
        }
        widgets::feedback(painter, &look, button, 16.0, &resp);
        widgets::focus_ring(painter, &look, button, 16.0, &resp);
        widgets::paint_icon(painter, button.center(), &FULL_SCREEN, Color32::WHITE);
        if resp
            .on_hover_text(if is_full {
                "Back to the chosen area"
            } else {
                "Record the whole screen"
            })
            .clicked()
        {
            if is_full {
                *o.rect = Some(o.before_full.take().unwrap_or_else(|| {
                    Rect::from_center_size(o.bounds.center(), o.bounds.size() * 0.75)
                }));
            } else {
                *o.before_full = Some(r);
                *o.rect = Some(o.bounds);
            }
            ctx.request_repaint();
        }

        let panel = panel::Panel {
            si: o.si,
            rect: panel_rect,
            open: &mut *o.options_open,
            settings: &mut *o.settings,
            devices: o.devices,
            has_ff: o.has_ff,
            save: o.save,
        };
        if panel::show(ui, &look, panel) {
            out = SelectOut::Record(r);
        }
        if let Some(m) = mouse.map(|m| m - offset)
            && (panel_rect.contains(m) || button.contains(m))
        {
            over_ui = true;
        }
    }
    // Over a menu (or a tooltip): the pointer is on it, not on the picture.
    if let Some(m) = mouse.map(|m| m - offset)
        && ctx
            .layer_id_at(m)
            .is_some_and(|l| l.order != egui::Order::Background)
    {
        over_ui = true;
    }
    if over_ui {
        ctx.set_cursor_icon(egui::CursorIcon::Default);
    }

    // The crosshair and the loupe: wherever a drag would start a new area.
    let cross = mouse.filter(|&m| match (o.shot, *o.rect) {
        (true, _) => !o.windows,
        (false, None) => !over_ui,
        (false, Some(r)) => {
            matches!(o.drag, Some(SelDrag::New(_)))
                || (o.drag.is_none() && !over_ui && edges_near(r, m, 8.0) == 0 && !r.contains(m))
        }
    });
    let px = cross.map(|m| o.grid.pixel_at(m));
    if let Some(px) = px {
        ctx.set_cursor_icon(egui::CursorIcon::None);
        crosshair(painter, full, screen_rect.min, o.grid.scale, px);
    }
    let choose = if o.shot && o.windows && o.has_mouse {
        Some(["Click a window", "Drag for an area", "Esc: cancel"])
    } else if o.shot && o.has_mouse {
        Some([
            "Drag to choose the area",
            "Enter: whole screen",
            "Esc: cancel",
        ])
    } else if !o.shot && o.rect.is_none() && o.has_mouse {
        Some([
            "Drag to choose the area to record",
            "Enter: whole screen",
            "Esc: cancel",
        ])
    } else {
        None
    };
    if let Some(parts) = choose {
        hint(
            painter,
            full,
            34.0,
            &parts,
            Color32::from_rgb(0xd3, 0xd6, 0xdd),
            area.map(|r| (to_local(r), false)),
            &[],
        );
    }
    if let (Some(px), Some(tex)) = (px, o.tex) {
        // The size of the area while dragging, else the position of the pixel.
        let (w, h) = match (o.drag, *o.rect) {
            (Some(_), Some(r)) => o
                .grid
                .rect_pixels(r)
                .map_or((0, 0), |p| (p[2] - p[0], p[3] - p[1])),
            _ => (px[0], px[1]),
        };
        let c = o
            .img
            .pixels()
            .get(px[1] as usize * o.img.width() + px[0] as usize)
            .map_or([0; 4], |c| c.to_srgba_unmultiplied());
        let mouse = screen_rect.min + vec2(px[0] as f32, px[1] as f32) / o.grid.scale;
        loupe(painter, full, mouse, tex, o.img.resolution(), px);
        readout(
            painter,
            full,
            mouse,
            &format!("{w} × {h}"),
            [c[0], c[1], c[2]],
        );
    }

    // macOS: the other screens' lines go when the mouse leaves; nothing else wakes a window
    // the mouse is not on. Linux asks for that repaint when the pointer changes screens.
    if cfg!(target_os = "macos") {
        ctx.request_repaint_after(Duration::from_millis(16));
    }
    let (enter, esc) = ctx.input(|i| (i.key_pressed(Key::Enter), i.key_pressed(Key::Escape)));
    // Esc closes an open menu first. Enter goes to the button the keyboard is on, if any; with
    // a menu open it never records.
    if (esc && !menu_open) || ctx.input(|i| i.viewport().close_requested()) {
        out = SelectOut::Cancel;
    } else if let Some(r) = o.shot_taken {
        out = SelectOut::Shot(r);
    } else if enter && o.shot {
        // The screen with the pointer, not that of the window with the key focus.
        out = SelectOut::Shot(o.mouse_screen);
    } else if enter && menu_open {
        // A row the keyboard is on has taken it already. Without one the menu closes, also
        // when the keyboard has moved on to the record button.
        if !button_focused || matches!(out, SelectOut::Record(_)) {
            egui::Popup::close_all(&ctx);
            ctx.request_repaint();
        }
        out = SelectOut::None;
    } else if enter && !button_focused {
        out = SelectOut::Record(o.rect.unwrap_or(o.mouse_screen));
    }
    end_style(&ctx);
    out
}

/// Where the size pill and the full screen button, `width` across, go: at the top right inside
/// the area `lr`. Where they would cover a handle there, the panel or the hint of `hint_width`,
/// they take the first place that is free of all three: inside the area above the panel, then
/// above, below or beside the area or the panel, and last a corner of the screen.
fn size_group(lr: Rect, full: Rect, panel_rect: Rect, hint_width: f32, width: f32) -> Rect {
    const HEIGHT: f32 = 32.0;
    // Moved onto the screen, not closer than `top` to its upper edge.
    let at = |x: f32, y: f32, top: f32| {
        let x = x.min(full.max.x - 4.0 - width).max(full.min.x + 4.0);
        let y = y.min(full.max.y - 4.0 - HEIGHT).max(full.min.y + top);
        Rect::from_min_size(pos2(x, y), vec2(width, HEIGHT))
    };
    let free = |r: Rect| {
        let hint = hint_rect(
            full,
            hint_width,
            AREA_HINT_BOTTOM,
            Some((lr, true)),
            &[panel_rect, r],
        );
        !panel::covers_handle(r, lr) && !r.intersects(panel_rect.expand(6.0)) && !r.intersects(hint)
    };
    let middle = lr.center().x - width / 2.0;
    let panel_middle = panel_rect.center().x - width / 2.0;
    let over_panel = panel_rect.min.y - 8.0 - HEIGHT;
    let inside = at(lr.max.x - 16.0 - width, lr.min.y + 16.0, 4.0);
    let above_panel = Some(at(panel_middle, over_panel, 4.0)).filter(|r| lr.contains_rect(*r));
    let right = lr.max.x + panel::APART;
    let left = lr.min.x - panel::APART - width;
    // Outside the area they stay as far down as the hint does: below the Mac's notch.
    let outside = [
        (middle, lr.min.y - panel::APART - HEIGHT),
        (middle, lr.max.y + panel::APART),
        (panel_middle, panel_rect.max.y + 8.0),
        (panel_middle, over_panel),
        (right, lr.min.y),
        (left, lr.min.y),
        (right, lr.max.y - HEIGHT),
        (left, lr.max.y - HEIGHT),
        (full.max.x, full.min.y),
        (full.min.x, full.min.y),
        (full.max.x, full.max.y),
        (full.min.x, full.max.y),
    ];
    [Some(inside), above_panel]
        .into_iter()
        .flatten()
        .chain(outside.into_iter().map(|(x, y)| at(x, y, HINT_TOP)))
        .find(|r| free(*r))
        .unwrap_or(inside)
}

pub(super) fn dim_around(painter: &egui::Painter, full: Rect, lr: Rect) {
    for d in [
        Rect::from_min_max(full.min, pos2(full.max.x, lr.min.y)),
        Rect::from_min_max(pos2(full.min.x, lr.max.y), full.max),
        Rect::from_min_max(pos2(full.min.x, lr.min.y), pos2(lr.min.x, lr.max.y)),
        Rect::from_min_max(pos2(lr.max.x, lr.min.y), pos2(full.max.x, lr.max.y)),
    ] {
        let d = d.intersect(full);
        if d.is_positive() {
            painter.rect_filled(d, 0.0, DIM);
        }
    }
}

/// The middles of the eight handles of an area.
pub(super) fn handle_points(r: Rect) -> [Pos2; 8] {
    [
        r.left_top(),
        r.right_top(),
        r.left_bottom(),
        r.right_bottom(),
        r.center_top(),
        r.center_bottom(),
        r.left_center(),
        r.right_center(),
    ]
}

/// The eight round handles of a recording's area.
fn handles(painter: &egui::Painter, lr: Rect) {
    for c in handle_points(lr) {
        drop_shadow(
            painter,
            Rect::from_center_size(c, vec2(12.0, 12.0)),
            6.0,
            1,
            4,
            black(0.4),
        );
        painter.circle_filled(c, 6.0, Color32::WHITE);
        painter.circle_stroke(c, 6.0, Stroke::new(0.5, black(0.4)));
    }
}

/// The two lines of the crosshair, one physical pixel wide, through pixel `px` of a screen
/// whose top-left is at `origin` (in the window).
fn crosshair(painter: &egui::Painter, full: Rect, origin: Pos2, scale: f32, px: [u32; 2]) {
    let one = 1.0 / scale;
    let (x, y) = (origin.x + px[0] as f32 * one, origin.y + px[1] as f32 * one);
    let color = white(0.55);
    // In two parts: where the lines cross, the see-through white would add up.
    painter.rect_filled(
        Rect::from_min_max(pos2(x, full.min.y), pos2(x + one, full.max.y)),
        0.0,
        color,
    );
    painter.rect_filled(
        Rect::from_min_max(pos2(full.min.x, y), pos2(x, y + one)),
        0.0,
        color,
    );
    painter.rect_filled(
        Rect::from_min_max(pos2(x + one, y), pos2(full.max.x, y + one)),
        0.0,
        color,
    );
}

/// Where the loupe goes for the mouse at `mouse`: at its bottom right, left of it or above
/// where that would leave the screen.
fn loupe_rect(full: Rect, mouse: Pos2) -> Rect {
    // Between loupe and mouse, the room of the card below the loupe, and left to the edge.
    let (apart, card, margin) = (20.0, CARD_GAP + CARD_HEIGHT, 12.0);
    let beside = apart + LOUPE;
    let x = if mouse.x + beside > full.max.x {
        mouse.x - beside
    } else {
        mouse.x + apart
    };
    let y = if mouse.y + beside + card + margin > full.max.y {
        mouse.y - beside - card
    } else {
        mouse.y + apart
    };
    Rect::from_min_size(pos2(x, y), vec2(LOUPE, LOUPE))
}

/// The round loupe: the pixels around pixel `px`, magnified, the middle one framed. Past the
/// edge of the picture the edge pixel repeats.
fn loupe(
    painter: &egui::Painter,
    full: Rect,
    mouse: Pos2,
    tex: &TextureHandle,
    img_size: [usize; 2],
    px: [u32; 2],
) {
    let r = loupe_rect(full, mouse);
    let (c, radius) = (r.center(), LOUPE / 2.0);
    drop_shadow(painter, r, radius, 7, 20, black(0.5));
    // egui draws a circle's line outside its radius.
    painter.circle_stroke(c, radius, Stroke::new(0.5, black(0.6)));
    // The middle pixel sits in the middle of the circle.
    let half = LOUPE / CELL / 2.0;
    let (w, h) = (img_size[0].max(1) as f32, img_size[1].max(1) as f32);
    let uv = Rect::from_min_max(
        pos2(
            (px[0] as f32 + 0.5 - half) / w,
            (px[1] as f32 + 0.5 - half) / h,
        ),
        pos2(
            (px[0] as f32 + 0.5 + half) / w,
            (px[1] as f32 + 0.5 + half) / h,
        ),
    );
    painter.add(RectShape::filled(r, radius, Color32::WHITE).with_texture(tex.id(), uv));
    // The pixel grid.
    let line = black(0.13);
    let inset = (LOUPE - PIXELS as f32 * CELL) / 2.0;
    for i in 0..=PIXELS {
        let at = inset + i as f32 * CELL;
        let off = at + 0.5 - radius;
        let chord = (radius * radius - off * off).max(0.0).sqrt();
        painter.rect_filled(
            Rect::from_min_max(
                pos2(r.min.x + at, c.y - chord),
                pos2(r.min.x + at + 1.0, c.y + chord),
            ),
            0.0,
            line,
        );
        painter.rect_filled(
            Rect::from_min_max(
                pos2(c.x - chord, r.min.y + at),
                pos2(c.x + chord, r.min.y + at + 1.0),
            ),
            0.0,
            line,
        );
    }
    inner_shade(painter, c, radius);
    // The middle pixel.
    let cell = Rect::from_min_size(
        r.min + Vec2::splat(inset + (PIXELS / 2) as f32 * CELL),
        Vec2::splat(CELL + 1.0),
    );
    painter.rect_stroke(
        cell,
        0.0,
        Stroke::new(1.0, Color32::BLACK),
        StrokeKind::Outside,
    );
    painter.rect_stroke(
        cell,
        0.0,
        Stroke::new(1.0, Color32::WHITE),
        StrokeKind::Inside,
    );
    painter.rect_stroke(
        cell.shrink(1.0),
        0.0,
        Stroke::new(0.5, Color32::BLACK),
        StrokeKind::Inside,
    );
    // The white ring.
    painter.circle_stroke(c, radius - 3.5, Stroke::new(0.5, black(0.3)));
    painter.circle_stroke(c, radius - 3.0, Stroke::new(3.0, Color32::WHITE));
}

/// The soft shade inside the loupe's rim, stronger at the top (CSS: inset 0 3.9px 8.8px, black
/// at 0.22). egui has no inner shadows, so it is a ring of triangles.
fn inner_shade(painter: &egui::Painter, c: Pos2, radius: f32) {
    const STEPS: u32 = 72;
    const DEPTHS: [f32; 6] = [2.0, 3.9, 5.8, 8.2, 11.7, 16.6];
    // The share of a blurred edge (standard deviation 4.4) that lies `x` points outside of it.
    let covered = |x: f32| {
        let t = x / 4.4;
        0.5 * (1.0 + t.signum() * (1.0 - (-2.0 * t * t / std::f32::consts::PI).exp()).sqrt())
    };
    let mut mesh = Mesh::default();
    for i in 0..=STEPS {
        let a = i as f32 / STEPS as f32 * std::f32::consts::TAU;
        let dir = vec2(a.cos(), a.sin());
        for (k, depth) in DEPTHS.iter().enumerate() {
            let p = dir * (radius - depth);
            let alpha = if k + 1 == DEPTHS.len() {
                0.0
            } else {
                0.22 * covered((p - vec2(0.0, 3.9)).length() - radius)
            };
            mesh.colored_vertex(c + p, black(alpha));
        }
    }
    let n = DEPTHS.len() as u32;
    for i in 0..STEPS {
        for k in 0..n - 1 {
            let a = i * n + k;
            mesh.add_triangle(a, a + 1, a + n);
            mesh.add_triangle(a + 1, a + n + 1, a + n);
        }
    }
    painter.add(mesh);
}

/// The card under the loupe: the size, and below it the colour under the crosshair. As wide
/// as the loupe, wider only for numbers that do not fit.
fn readout(painter: &egui::Painter, full: Rect, mouse: Pos2, size: &str, c: [u8; 3]) {
    let l = loupe_rect(full, mouse);
    let strong = font(12.0, 600);
    let hex = painter.layout_no_wrap(
        format!("{:02X}{:02X}{:02X}", c[0], c[1], c[2]),
        font(11.0, 400),
        Color32::from_rgb(0xc3, 0xc6, 0xce),
    );
    let size_width = digits_width(painter, size, &strong);
    // The swatch, the gap and the colour's code.
    let row_width = 8.0 + 4.0 + hex.size().x;
    let width = LOUPE.max(size_width.max(row_width) + 14.0);
    let x = (l.center().x - width / 2.0).clamp(
        full.min.x + 4.0,
        (full.max.x - 4.0 - width).max(full.min.x + 4.0),
    );
    let r = Rect::from_min_size(pos2(x, l.max.y + CARD_GAP), vec2(width, CARD_HEIGHT));
    glass(painter, r, 10.0, true);
    digits(
        painter,
        pos2(r.center().x - size_width / 2.0, r.min.y + 12.0),
        size,
        &strong,
        Color32::WHITE,
    );
    let row = pos2(r.center().x - row_width / 2.0, r.min.y + 27.0);
    let swatch = Rect::from_min_size(pos2(row.x, row.y - 4.0), Vec2::splat(8.0));
    painter.rect_filled(swatch, 2.0, Color32::from_rgb(c[0], c[1], c[2]));
    painter.rect_stroke(
        swatch,
        2.0,
        Stroke::new(1.0, white(0.5)),
        StrokeKind::Inside,
    );
    painter.galley(
        pos2(swatch.max.x + 4.0, row.y - hex.size().y / 2.0),
        hex,
        Color32::WHITE,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_loupe_stays_on_the_screen() {
        let full = Rect::from_min_size(Pos2::ZERO, vec2(1440.0, 900.0));
        for m in [
            pos2(0.0, 0.0),
            pos2(1439.0, 0.0),
            pos2(0.0, 899.0),
            pos2(1439.0, 899.0),
            pos2(700.0, 450.0),
        ] {
            let l = loupe_rect(full, m);
            // With the card below it.
            assert!(
                full.contains_rect(l.with_max_y(l.max.y + CARD_GAP + CARD_HEIGHT)),
                "{m:?}: {l:?}"
            );
            assert!(!l.contains(m));
        }
    }

    /// The panel and the size group of the area `lr` as the overlay lays them out.
    fn layout(lr: Rect, full: Rect, open: bool, hint_width: f32, width: f32) -> (Rect, Rect) {
        let panel_rect = panel::place(lr, full, panel::height(open, true));
        let group = size_group(lr, full, panel_rect, hint_width, width);
        (panel_rect, group)
    }

    /// Lengths and positions of an area along a screen side `side` long: from the smallest
    /// area to the whole side, at both ends, near them and in between.
    fn spans(side: f32, lengths: &[f32]) -> Vec<(f32, f32)> {
        let mut spans = Vec::new();
        for &len in lengths {
            let room = side - len;
            for at in [0.0, 4.0, 10.0, 30.0, 45.0, 60.0, 75.0, 90.0, 130.0] {
                spans.extend([(at, len), (room - at, len)]);
            }
            spans.extend([(room * 0.25, len), (room * 0.5, len), (room * 0.75, len)]);
        }
        spans.retain(|&(at, len)| at >= 0.0 && at + len <= side);
        spans
    }

    #[test]
    fn the_size_pill_leaves_handles_panel_and_hint_free() {
        for screen in [vec2(1280.0, 800.0), vec2(1920.0, 1200.0)] {
            let full = Rect::from_min_size(Pos2::ZERO, screen);
            let (w, h) = (screen.x, screen.y);
            let widths = [
                16.0,
                20.0,
                40.0,
                120.0,
                200.0,
                360.0,
                500.0,
                900.0,
                w - 20.0,
                w,
            ];
            let heights = [
                16.0,
                20.0,
                40.0,
                70.0,
                100.0,
                130.0,
                170.0,
                400.0,
                h - 100.0,
                h,
            ];
            let ys = spans(h, &heights);
            for (x, aw) in spans(w, &widths) {
                for &(y, ah) in &ys {
                    let lr = Rect::from_min_size(pos2(x, y), vec2(aw, ah));
                    for open in [false, true] {
                        let (panel_rect, group) = layout(lr, full, open, 690.0, 160.0);
                        let what = format!("{screen:?} {lr:?} open {open}: {group:?}");
                        assert!(full.contains_rect(group), "off screen, {what}");
                        assert!(!panel::covers_handle(group, lr), "pill on handle, {what}");
                        assert!(!group.intersects(panel_rect), "pill on panel, {what}");
                        let hint = hint_rect(
                            full,
                            690.0,
                            AREA_HINT_BOTTOM,
                            Some((lr, true)),
                            &[panel_rect, group],
                        );
                        assert!(!group.intersects(hint), "pill on hint, {what}");
                        assert!(full.contains_rect(panel_rect), "panel off screen, {what}");
                        // With the options open it may lie over the area.
                        if !open {
                            assert!(
                                !panel::covers_handle(panel_rect, lr),
                                "panel on handle, {what}"
                            );
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn the_size_pill_keeps_its_place_where_that_is_free() {
        let full = Rect::from_min_size(Pos2::ZERO, vec2(1920.0, 1200.0));
        let area = |x: f32, y: f32, w: f32, h: f32| Rect::from_min_size(pos2(x, y), vec2(w, h));
        let group = |lr| layout(lr, full, false, 540.0, 150.0).1;
        // At the top right inside the area, also on the whole screen.
        for lr in [area(240.0, 150.0, 1440.0, 900.0), full] {
            assert_eq!(
                group(lr).right_top(),
                pos2(lr.max.x - 16.0, lr.min.y + 16.0)
            );
        }
        // Where the panel is in the way there: above it.
        let lr = area(700.0, 500.0, 400.0, 150.0);
        let panel_rect = layout(lr, full, false, 540.0, 150.0).0;
        assert_eq!(group(lr).max.y, panel_rect.min.y - 8.0);
        // Too short for that: above the area, not on the handle in the middle of its top.
        for h in [70.0, 100.0, 125.0, 130.0] {
            let lr = area(700.0, 500.0, 360.0, h);
            assert_eq!(group(lr).center_bottom(), pos2(880.0, 488.0), "{h}");
        }
    }
}
