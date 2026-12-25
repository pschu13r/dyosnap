//! The picture editor canvas: draw, select, move, type text, crop.

use crate::app::widgets::{Button, Look, Tone, control};
use crate::doc::{self, Doc, Shape, Style};
use ab_glyph::FontVec;
use egui::{
    Color32, CursorIcon, FontFamily, FontId, Id, Key, Pos2, Rect, Sense, Stroke, StrokeKind,
    TextureHandle, TextureOptions, Ui, Vec2, pos2, vec2,
};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Arrow,
    Rect,
    Line,
    Ellipse,
    Pen,
    Highlight,
    Text,
    Callout,
    Step,
    Blur,
    Crop,
}

/// The egui font for annotation text of `px` image pixels (already scaled to the screen).
/// The factor makes egui's em-based size match the size the final picture is drawn with.
pub fn annot_font(font: &FontVec, px: f32) -> FontId {
    FontId::new(
        px * doc::egui_size_factor(font),
        FontFamily::Name("annot".into()),
    )
}

enum Drag {
    New {
        start: Pos2,
        cur: Pos2,
        pts: Vec<Pos2>,
    },
    Move {
        idx: usize,
        last: Pos2,
        before: Doc,
        moved: bool,
    },
    /// Dragging one handle of the selected shape; `off` leads from the pointer to the point being moved.
    Resize {
        idx: usize,
        handle: usize,
        off: Vec2,
        before: Doc,
        moved: bool,
    },
    Crop {
        start: Pos2,
    },
}

/// Air between the visible ink and the selection frame, in screen points.
const FRAME_AIR: f32 = 2.0;

/// The preview of a dragged shape that is drawn by the final renderer: the shape it
/// was made from, the image area it covers, its scale and its texture.
struct Patch {
    shape: Shape,
    area: Rect,
    scale: f32,
    tex: TextureHandle,
}

/// The preview of the pen or highlighter stroke being drawn.
struct Live {
    stroke: doc::LiveStroke,
    tex: TextureHandle,
}

/// The point a shape shown as a patch is shifted by.
fn anchor(s: &Shape) -> Option<Pos2> {
    match s {
        Shape::Pen { pts, .. } | Shape::Highlight { pts, .. } => pts.first().copied(),
        Shape::Text { pos, .. } | Shape::Step { pos, .. } | Shape::Callout { pos, .. } => {
            Some(*pos)
        }
        _ => None,
    }
}

struct TextState {
    pos: Pos2,
    tip: Option<Pos2>,
    text: String,
    style: Style,
    replace: Option<usize>,
    focus: bool,
}

pub struct ResizeDlg {
    pub w: u32,
    pub h: u32,
    pub keep: bool,
}

pub struct Editor {
    pub doc: Doc,
    undo: Vec<Doc>,
    redo: Vec<Doc>,
    tex: Option<TextureHandle>,
    tex_dirty: bool,
    patch: Option<Patch>,
    live: Option<Live>,
    skip: Option<usize>,
    /// The shape whose restyling already has its undo step, while one drag of a slider
    /// goes on (see `end_restyle`).
    restyled: Option<usize>,
    pub name: String,
    pub saved: Option<PathBuf>,
    pub saved_name: String,
    /// Image pixels per screen point (2 for Retina captures).
    pub ppp: f32,
    /// The resolution (dots per inch across and down) every written file of the picture
    /// carries. None on Linux and for a picture that came without one.
    pub dpi: Option<[f32; 2]>,
    pub selected: Option<usize>,
    drag: Option<Drag>,
    text: Option<TextState>,
    pub crop: Option<Rect>,
    pub resize: Option<ResizeDlg>,
    pub zoom: f32,
    /// Goes up with every change to the picture (used to copy each edit to the clipboard).
    pub version: u64,
    /// Zoom chosen by the person, relative to "fit in window" (1.0 = fit).
    pub view_zoom: f32,
    /// How far the picture was moved while zoomed in, in screen points.
    pub pan: Vec2,
    /// Set while the base picture is still the one in `latest-capture.png` (see `app/last_edit.rs`).
    latest_base: Option<std::sync::Weak<image::RgbaImage>>,
    /// The `version` at the time a newer capture made this edit obsolete (see `outdate`).
    outdated: Option<u64>,
    /// Where the picture came from, as far as "Open Latest Image" cares.
    pub origin: Origin,
    /// Set by the new editor; `None` is the older look with a margin and a checkerboard.
    pub stage: Option<Stage>,
}

const MAX_UNDO: usize = 40;

/// Where the picture in an editor came from (see `app/last_edit.rs`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Origin {
    /// A file or the clipboard.
    #[default]
    Other,
    /// The newest capture.
    Latest,
    /// The saved edit, which the slot still holds.
    Slot,
    /// The saved edit, after the slot took the editor that this one replaced.
    Traded,
}

/// The bar above and the strip below the picture in the new editor, in points.
pub const TOP_BAR_H: f32 = 60.0;
pub const BOTTOM_STRIP_H: f32 = 64.0;
/// The smallest editor window: the bars fit its width, the menus its height.
pub const MIN_WINDOW: Vec2 = vec2(772.0, 360.0);
/// How much of the screen's width and height a new editor window takes at most.
const SCREEN_SHARE: f32 = 0.75;

/// The canvas of the new editor: the picture flush in its area on a flat stage.
#[derive(Clone, Copy)]
pub struct Stage {
    pub color: Color32,
}

/// The size in points of a picture of `px` pixels taken at `ppp` pixels per point. It comes
/// from the picture alone, so it looks equally large on every screen.
pub fn natural_size(px: [u32; 2], ppp: f32) -> Vec2 {
    vec2(px[0] as f32, px[1] as f32) / ppp
}

/// The editor window for a picture of `natural` points on a screen with `screen` points
/// free: its size, and whether the picture fills the space between the bars exactly, so
/// that resizing can keep its shape.
pub fn window_for(natural: Vec2, screen: Vec2) -> (Vec2, bool) {
    let bars = TOP_BAR_H + BOTTOM_STRIP_H;
    let max = screen * SCREEN_SHARE - vec2(0.0, bars);
    let k = (max.x / natural.x).min(max.y / natural.y).min(1.0);
    let pic = (natural * k).round();
    let size = vec2(pic.x.max(MIN_WINDOW.x), (pic.y + bars).max(MIN_WINDOW.y));
    let flush = (size.x - pic.x).abs() < 1.0 && (size.y - bars - pic.y).abs() < 1.0;
    (size, flush)
}

impl Editor {
    /// Drops the picture on the graphics card; the next frame sends it again.
    #[cfg_attr(not(target_os = "linux"), allow(dead_code))]
    pub fn forget_texture(&mut self) {
        self.tex = None;
        self.patch = None;
        self.live = None;
        self.tex_dirty = true;
    }

    pub fn new(img: image::RgbaImage, name: String, ppp: f32) -> Self {
        Self {
            doc: Doc {
                base: Arc::new(img),
                shapes: Vec::new(),
            },
            undo: Vec::new(),
            redo: Vec::new(),
            tex: None,
            tex_dirty: true,
            patch: None,
            live: None,
            skip: None,
            restyled: None,
            name,
            saved: None,
            saved_name: String::new(),
            ppp: ppp.max(1.0),
            dpi: None,
            selected: None,
            drag: None,
            text: None,
            crop: None,
            resize: None,
            zoom: 1.0,
            version: 0,
            view_zoom: 1.0,
            pan: Vec2::ZERO,
            latest_base: None,
            outdated: None,
            origin: Origin::Other,
            stage: None,
        }
    }

    /// Notes that the base picture is the file kept for "Open Latest Image".
    pub fn mark_latest_base(&mut self) {
        self.latest_base = Some(Arc::downgrade(&self.doc.base));
    }

    pub fn forget_latest_base(&mut self) {
        self.latest_base = None;
    }

    /// Whether the base picture is still exactly that file (no crop or resize since).
    pub fn base_is_latest(&self) -> bool {
        self.latest_base
            .as_ref()
            .and_then(std::sync::Weak::upgrade)
            .is_some_and(|b| Arc::ptr_eq(&b, &self.doc.base))
    }

    /// Notes that a newer capture is the latest picture now: this one is not kept for
    /// "Open Latest Image" any more, unless it is edited again. Typed text counts as part
    /// of the old edit.
    pub fn outdate(&mut self) {
        self.commit_text();
        self.forget_latest_base();
        self.origin = Origin::Other;
        self.outdated = Some(self.version);
    }

    pub fn is_outdated(&self) -> bool {
        self.outdated == Some(self.version)
    }

    /// Whether this editor is written into the slot of "Open Latest Image" when it goes. One
    /// that was only opened and looked at does not overwrite the edit kept there.
    pub fn goes_into_slot(&self, slot_taken: bool) -> bool {
        let edited = self.can_undo()
            || self.can_redo()
            || matches!(self.origin, Origin::Slot | Origin::Traded);
        !self.is_outdated() && (edited || !slot_taken)
    }

    /// Back to "fit in window".
    pub fn reset_view(&mut self) {
        self.view_zoom = 1.0;
        self.pan = Vec2::ZERO;
    }

    pub fn zoom_by(&mut self, f: f32) {
        self.view_zoom = (self.view_zoom * f).clamp(0.2, 16.0);
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    fn push_undo(&mut self, before: Doc) {
        self.undo.push(before);
        if self.undo.len() > MAX_UNDO {
            self.undo.remove(0);
        }
        self.redo.clear();
        self.restyled = None;
    }

    fn changed(&mut self) {
        self.tex_dirty = true;
        self.version += 1;
    }

    /// Something is still being drawn, moved or typed.
    pub fn is_busy(&self) -> bool {
        self.drag.is_some() || self.text.is_some()
    }

    pub fn undo(&mut self) {
        self.commit_text();
        self.end_restyle();
        if let Some(d) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.doc, d));
            self.selected = None;
            self.skip = None;
            self.changed();
        }
    }

    pub fn redo(&mut self) {
        self.commit_text();
        self.end_restyle();
        if let Some(d) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.doc, d));
            self.selected = None;
            self.skip = None;
            self.changed();
        }
    }

    pub fn is_editing_text(&self) -> bool {
        self.text.is_some()
    }

    pub fn delete_selected(&mut self) {
        if let Some(i) = self.selected.take()
            && i < self.doc.shapes.len()
        {
            let before = self.doc.clone();
            self.doc.shapes.remove(i);
            self.push_undo(before);
            self.changed();
        }
    }

    /// Adds a new shape as one undo step and selects it.
    fn add_shape(&mut self, s: Shape) {
        let before = self.doc.clone();
        self.doc.shapes.push(s);
        self.push_undo(before);
        self.selected = Some(self.doc.shapes.len() - 1);
        self.changed();
    }

    fn new_step(&self, pos: Pos2, style: Style) -> Shape {
        Shape::Step {
            pos,
            n: doc::next_step(&self.doc.shapes),
            style,
        }
    }

    /// Gives the selected shape and the text being typed this style. The changes to one
    /// shape are one undo step until `end_restyle`, so a dragged slider does not fill the
    /// history.
    pub fn restyle_selected(&mut self, style: Style) {
        if let Some(i) = self.selected
            && let Some(s) = self.doc.shapes.get(i)
            && s.style().is_some()
            && s.style() != Some(style)
        {
            let before = (self.restyled != Some(i)).then(|| self.doc.clone());
            self.doc.shapes[i].set_style(style);
            if let Some(before) = before {
                self.push_undo(before);
                self.restyled = Some(i);
            }
            self.changed();
        }
        if let Some(t) = &mut self.text {
            t.style = style;
        }
    }

    /// The drag that was restyling is over: the next change is an undo step of its own.
    pub fn end_restyle(&mut self) {
        self.restyled = None;
    }

    /// Ends what belongs to the tool used until now, as `tool` is chosen: typed text goes
    /// onto the picture, and a crop frame stays only with the crop tool.
    pub fn switch_tool(&mut self, tool: Tool) {
        self.commit_text();
        if tool != Tool::Crop {
            self.crop = None;
            // Else a frame still being dragged would come back.
            if matches!(self.drag, Some(Drag::Crop { .. })) {
                self.drag = None;
            }
        }
    }

    pub fn commit_text(&mut self) {
        let Some(t) = self.text.take() else { return };
        self.skip = None;
        let text = t.text.trim_end().to_string();
        let before = self.doc.clone();
        let new_shape = if text.trim().is_empty() {
            None
        } else if let Some(tip) = t.tip {
            Some(Shape::Callout {
                tip,
                pos: t.pos,
                text,
                style: t.style,
            })
        } else {
            Some(Shape::Text {
                pos: t.pos,
                text,
                style: t.style,
            })
        };
        match (t.replace, new_shape) {
            (Some(i), Some(s)) if i < self.doc.shapes.len() => {
                if self.doc.shapes[i] != s {
                    self.doc.shapes[i] = s;
                    self.push_undo(before);
                }
                self.selected = Some(i);
            }
            (Some(i), None) if i < self.doc.shapes.len() => {
                self.doc.shapes.remove(i);
                self.push_undo(before);
                self.selected = None;
            }
            (None, Some(s)) => {
                self.doc.shapes.push(s);
                self.push_undo(before);
                self.selected = Some(self.doc.shapes.len() - 1);
            }
            _ => {}
        }
        self.changed();
    }

    pub fn apply_crop(&mut self) {
        self.reset_view();
        if let Some(r) = self.crop.take()
            && let Some(d) = doc::crop(&self.doc, r)
        {
            let before = std::mem::replace(&mut self.doc, d);
            self.push_undo(before);
            self.selected = None;
            self.changed();
        }
    }

    pub fn apply_resize(&mut self, font: &FontVec, w: u32, h: u32) {
        self.reset_view();
        let d = doc::resize(&self.doc, font, w, h);
        let before = std::mem::replace(&mut self.doc, d);
        self.push_undo(before);
        self.selected = None;
        self.changed();
    }

    pub fn flatten(&self, font: &FontVec) -> image::RgbaImage {
        doc::render(&self.doc, font, None)
    }

    /// Draws the canvas and handles drawing with the current tool.
    pub fn canvas(
        &mut self,
        ui: &mut Ui,
        tool: Tool,
        style: Style,
        font: &FontVec,
        checker: &TextureHandle,
    ) {
        let rect = ui.max_rect();
        let painter = ui.painter_at(rect);
        match self.stage {
            Some(stage) => {
                painter.rect_filled(rect, 0.0, stage.color);
            }
            None => {
                painter.image(
                    checker.id(),
                    rect,
                    Rect::from_min_max(
                        pos2(0.0, 0.0),
                        pos2(rect.width() / 16.0, rect.height() / 16.0),
                    ),
                    Color32::WHITE,
                );
            }
        }

        if self.tex_dirty {
            self.tex_dirty = false;
            let img = doc::render(&self.doc, font, self.skip);
            let ci = egui::ColorImage::from_rgba_unmultiplied(
                [img.width() as usize, img.height() as usize],
                img.as_raw(),
            );
            drop(img);
            match &mut self.tex {
                Some(t) => t.set(ci, TextureOptions::LINEAR),
                None => self.tex = Some(ui.ctx().load_texture("doc", ci, TextureOptions::LINEAR)),
            }
        }

        let size = self.doc.size();
        let margin = if self.stage.is_some() { 0.0 } else { 24.0 };
        let avail = (rect.size() - vec2(margin, margin) * 2.0).max(vec2(50.0, 50.0));
        // Big pictures shrink to fit the window; small ones show at their real size.
        let real = 1.0 / self.ppp;
        let (fx, fy) = (avail.x / size.x, avail.y / size.y);
        let mut fit = fx.min(fy).min(real);
        // A window made for the picture is whole points: cover the rounding, so no thin
        // line of the stage shows beside it.
        if self.stage.is_some() && fit < real && (fx - fy).abs() * size.max_elem() < 1.5 {
            fit = fx.max(fy).min(real);
        }

        // Pinch to zoom (or ⌘ + scroll) around the pointer; two-finger scroll moves the picture.
        if let Some(hover) = ui
            .input(|i| i.pointer.hover_pos())
            .filter(|p| rect.contains(*p))
        {
            let (zd, scroll) = ui.input(|i| (i.zoom_delta(), i.smooth_scroll_delta));
            if zd != 1.0 {
                let old = fit * self.view_zoom;
                let max_zoom = 8.0 / self.ppp;
                self.view_zoom = (self.view_zoom * zd).clamp(0.2, (max_zoom / fit).max(1.0));
                let new = fit * self.view_zoom;
                let old_origin = rect.center() - size * old / 2.0 + self.pan;
                let under = (hover - old_origin) / old;
                let new_origin = hover - under * new;
                self.pan = new_origin - (rect.center() - size * new / 2.0);
            }
            if scroll != Vec2::ZERO {
                self.pan += scroll;
            }
        }
        let zoom = fit * self.view_zoom;
        // Keep the picture centred when it fits, and never let it slide out of view.
        let shown = size * zoom;
        let limit = ((shown - avail) / 2.0 + vec2(margin, margin)).max(Vec2::ZERO);
        self.pan = self.pan.clamp(-limit, limit);
        self.zoom = zoom;
        let origin = rect.center() - size * zoom / 2.0 + self.pan;
        let to_screen = |p: Pos2| origin + p.to_vec2() * zoom;
        let to_img = |s: Pos2| pos2((s.x - origin.x) / zoom, (s.y - origin.y) / zoom);
        let img_rect = Rect::from_min_size(origin, size * zoom);

        // Drop shadow and picture.
        if self.stage.is_none() {
            painter.rect_filled(
                img_rect.translate(vec2(0.0, 3.0)).expand(2.0),
                2.0,
                Color32::from_black_alpha(70),
            );
        }
        if let Some(t) = &self.tex {
            painter.image(
                t.id(),
                img_rect,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }

        // In the new editor not a stop for Tab: there is nothing to do on the picture with the
        // keyboard alone.
        let sense = if self.stage.is_some() {
            Sense::CLICK | Sense::DRAG
        } else {
            Sense::click_and_drag()
        };
        let resp = ui.interact(rect, Id::new("canvas"), sense);
        let hover_img = resp.hover_pos().map(to_img);
        let tol = 6.0 / zoom;
        let hit = |p: Pos2, doc: &Doc| -> Option<usize> {
            (0..doc.shapes.len())
                .rev()
                .find(|&i| doc.shapes[i].hit(p, tol, font))
        };

        // Handles of the selected shape (only arrows, lines, rectangles and ovals have them).
        let handle_tol = 9.0 / zoom;
        let air = FRAME_AIR / zoom;
        let handle_hit = |p: Pos2, sel: Option<usize>, doc: &Doc| -> Option<(usize, usize)> {
            let i = sel?;
            doc.shapes
                .get(i)?
                .handle_at(p, handle_tol, font, air)
                .map(|h| (i, h))
        };
        let can_resize = self.text.is_none() && tool != Tool::Crop;
        let handle_cursor = |doc: &Doc, i: usize, h: usize| -> CursorIcon {
            let pts = doc.shapes[i].geometry_points();
            let (p, q) = if pts.len() == 2 {
                (pts[h], pts[1 - h])
            } else {
                (pts[h], pts[(h + 2) % 4])
            };
            if (p.x - q.x) * (p.y - q.y) >= 0.0 {
                CursorIcon::ResizeNwSe
            } else {
                CursorIcon::ResizeNeSw
            }
        };

        // Cursor
        if let Some(h) = hover_img {
            if let Some(Drag::Resize { idx, handle, .. }) = &self.drag {
                ui.ctx()
                    .set_cursor_icon(handle_cursor(&self.doc, *idx, *handle));
            } else if self.drag.is_none()
                && can_resize
                && let Some((i, hd)) = handle_hit(h, self.selected, &self.doc)
            {
                ui.ctx().set_cursor_icon(handle_cursor(&self.doc, i, hd));
            } else if self.drag.is_none() && tool != Tool::Crop && hit(h, &self.doc).is_some() {
                ui.ctx().set_cursor_icon(CursorIcon::Grab);
            } else if matches!(self.drag, Some(Drag::Move { .. })) {
                ui.ctx().set_cursor_icon(CursorIcon::Grabbing);
            } else if tool == Tool::Text || tool == Tool::Callout {
                ui.ctx().set_cursor_icon(CursorIcon::Text);
            } else {
                ui.ctx().set_cursor_icon(CursorIcon::Crosshair);
            }
        }

        // ---- interaction
        if resp.drag_started() {
            let start = ui
                .input(|i| i.pointer.press_origin())
                .map(to_img)
                .unwrap_or_default();
            self.commit_text();
            if tool == Tool::Crop {
                self.crop = None;
                self.drag = Some(Drag::Crop { start });
            } else if let Some((i, handle)) = handle_hit(start, self.selected, &self.doc) {
                // From the press to the shape's own point, not to the handle beside it,
                // so the shape does not jump.
                let off = self.doc.shapes[i].geometry_points()[handle] - start;
                self.skip = Some(i);
                self.tex_dirty = true;
                self.drag = Some(Drag::Resize {
                    idx: i,
                    handle,
                    off,
                    before: self.doc.clone(),
                    moved: false,
                });
            } else if let Some(i) = hit(start, &self.doc) {
                self.selected = Some(i);
                self.skip = Some(i);
                self.tex_dirty = true;
                self.drag = Some(Drag::Move {
                    idx: i,
                    last: start,
                    before: self.doc.clone(),
                    moved: false,
                });
            } else {
                self.selected = None;
                self.drag = Some(Drag::New {
                    start,
                    cur: start,
                    pts: vec![start],
                });
            }
        }
        if let Some(p) = resp.interact_pointer_pos().map(to_img)
            && resp.dragged()
        {
            let shift = ui.input(|i| i.modifiers.shift);
            match &mut self.drag {
                Some(Drag::New { start, cur, pts }) => {
                    let mut p = p;
                    if shift && matches!(tool, Tool::Rect | Tool::Ellipse | Tool::Blur) {
                        let d = p - *start;
                        let m = d.x.abs().max(d.y.abs());
                        p = *start + vec2(m * d.x.signum(), m * d.y.signum());
                    }
                    *cur = p;
                    if pts.last().is_none_or(|l| l.distance(p) > 1.0 / zoom) {
                        pts.push(p);
                    }
                }
                Some(Drag::Move {
                    idx, last, moved, ..
                }) => {
                    let d = p - *last;
                    if d.length_sq() > 0.0 {
                        if let Some(s) = self.doc.shapes.get_mut(*idx) {
                            s.translate(d);
                        }
                        *last = p;
                        *moved = true;
                    }
                }
                Some(Drag::Resize {
                    idx,
                    handle,
                    off,
                    moved,
                    ..
                }) => {
                    if let Some(s) = self.doc.shapes.get_mut(*idx) {
                        let n = s.with_handle_moved(*handle, p + *off, shift);
                        if n != *s {
                            *s = n;
                            *moved = true;
                        }
                    }
                }
                Some(Drag::Crop { start }) => {
                    let r = Rect::from_two_pos(*start, p)
                        .intersect(Rect::from_min_size(Pos2::ZERO, size));
                    self.crop = Some(r);
                }
                None => {}
            }
        }
        if resp.drag_stopped() {
            match self.drag.take() {
                Some(Drag::New { start, cur, pts }) => {
                    let min_len = 3.0 / zoom;
                    let big = start.distance(cur) > min_len;
                    let straight = ui.input(|i| i.modifiers.shift);
                    let shape = match tool {
                        Tool::Arrow if big => Some(Shape::Arrow {
                            a: start,
                            b: cur,
                            style,
                        }),
                        Tool::Line if big => Some(Shape::Line {
                            a: start,
                            b: cur,
                            style,
                        }),
                        Tool::Rect if big => Some(Shape::Rect {
                            a: start,
                            b: cur,
                            style,
                        }),
                        Tool::Ellipse if big => Some(Shape::Ellipse {
                            a: start,
                            b: cur,
                            style,
                        }),
                        Tool::Blur if big => Some(Shape::Blur { a: start, b: cur }),
                        Tool::Pen => Some(Shape::Pen { pts, style }),
                        Tool::Highlight if straight => Some(Shape::Highlight {
                            pts: vec![start, cur],
                            style,
                        }),
                        Tool::Highlight => Some(Shape::Highlight { pts, style }),
                        Tool::Step => Some(self.new_step(cur, style)),
                        Tool::Text => {
                            self.start_text(cur, None, style, None);
                            None
                        }
                        Tool::Callout => {
                            // Dragged from the text spot onto the object; a plain click points at the click.
                            if big {
                                self.start_text(start, Some(cur), style, None);
                            } else {
                                self.start_text(
                                    start - vec2(80.0, 60.0) * self.ppp,
                                    Some(start),
                                    style,
                                    None,
                                );
                            }
                            None
                        }
                        _ => None,
                    };
                    if let Some(s) = shape {
                        self.add_shape(s);
                    }
                }
                Some(Drag::Move { before, moved, .. } | Drag::Resize { before, moved, .. }) => {
                    if moved {
                        self.push_undo(before);
                    }
                    self.skip = None;
                    self.changed();
                }
                // Folding this `if` into a match guard would make the arm non-exhaustive.
                #[allow(clippy::collapsible_match)]
                Some(Drag::Crop { .. }) => {
                    if self
                        .crop
                        .is_some_and(|r| r.width() < 4.0 || r.height() < 4.0)
                    {
                        self.crop = None;
                    }
                }
                None => {}
            }
        }
        if resp.clicked()
            && let Some(p) = resp.interact_pointer_pos().map(to_img)
        {
            let was_editing = self.text.is_some();
            self.commit_text();
            match hit(p, &self.doc) {
                Some(i) if tool != Tool::Crop => self.selected = Some(i),
                _ => {
                    self.selected = None;
                    if !was_editing {
                        match tool {
                            Tool::Text => self.start_text(p, None, style, None),
                            Tool::Callout => self.start_text(
                                p - vec2(80.0, 60.0) * self.ppp,
                                Some(p),
                                style,
                                None,
                            ),
                            Tool::Step => {
                                let s = self.new_step(p, style);
                                self.add_shape(s);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        if resp.double_clicked()
            && let Some(p) = resp.interact_pointer_pos().map(to_img)
            && let Some(i) = hit(p, &self.doc)
        {
            match self.doc.shapes[i].clone() {
                Shape::Text { pos, text, style } => {
                    self.start_text(pos, None, style, Some(i));
                    self.text.as_mut().unwrap().text = text;
                }
                Shape::Callout {
                    tip,
                    pos,
                    text,
                    style,
                } => {
                    self.start_text(pos, Some(tip), style, Some(i));
                    self.text.as_mut().unwrap().text = text;
                }
                _ => {}
            }
        }

        // ---- live previews
        if let Some(Drag::New { start, cur, pts }) = &self.drag {
            let s = match tool {
                Tool::Arrow => Some(Shape::Arrow {
                    a: *start,
                    b: *cur,
                    style,
                }),
                Tool::Line => Some(Shape::Line {
                    a: *start,
                    b: *cur,
                    style,
                }),
                Tool::Rect => Some(Shape::Rect {
                    a: *start,
                    b: *cur,
                    style,
                }),
                Tool::Ellipse => Some(Shape::Ellipse {
                    a: *start,
                    b: *cur,
                    style,
                }),
                Tool::Blur => Some(Shape::Blur { a: *start, b: *cur }),
                Tool::Pen => Some(Shape::Pen {
                    pts: pts.clone(),
                    style,
                }),
                Tool::Highlight if ui.input(|i| i.modifiers.shift) => Some(Shape::Highlight {
                    pts: vec![*start, *cur],
                    style,
                }),
                Tool::Highlight => Some(Shape::Highlight {
                    pts: pts.clone(),
                    style,
                }),
                Tool::Step => Some(self.new_step(*cur, style)),
                Tool::Callout => Some(Shape::Arrow {
                    a: *start,
                    b: *cur,
                    style,
                }),
                _ => None,
            };
            if let Some(s) = s {
                let shown = rect.intersect(img_rect);
                let view = Rect::from_min_max(to_img(shown.min), to_img(shown.max));
                self.paint_preview(
                    &painter.with_clip_rect(shown),
                    &s,
                    &to_screen,
                    zoom,
                    font,
                    Some(view),
                );
            }
        }
        if let Some(Drag::Move { idx, .. } | Drag::Resize { idx, .. }) = &self.drag
            && let Some(s) = self.doc.shapes.get(*idx).cloned()
        {
            self.paint_preview(
                &painter.with_clip_rect(rect.intersect(img_rect)),
                &s,
                &to_screen,
                zoom,
                font,
                None,
            );
        }
        if self.drag.is_none() {
            self.patch = None;
            self.live = None;
        }

        // Selection outline
        if let Some(i) = self.selected
            && self.text.is_none()
            && let Some(s) = self.doc.shapes.get(i)
        {
            let f = s.frame(font, FRAME_AIR / zoom);
            let r = Rect::from_min_max(to_screen(f.min), to_screen(f.max));
            match s {
                // The two end handles say it all.
                Shape::Arrow { .. } | Shape::Line { .. } => {}
                Shape::Blur { .. } => {
                    // Flush with the blurred area, no extra outline.
                    if !matches!(self.drag, Some(Drag::Move { .. } | Drag::Resize { .. })) {
                        marquee_rect(&painter, r);
                    }
                }
                _ => dashed_rect(&painter, r, Color32::from_rgb(90, 140, 255)),
            }
            for h in s.handle_points(font, FRAME_AIR / zoom) {
                let hr = Rect::from_center_size(to_screen(h), Vec2::splat(8.0));
                painter.rect_filled(hr, 1.0, Color32::WHITE);
                painter.rect_stroke(
                    hr,
                    1.0,
                    Stroke::new(1.5, Color32::from_rgb(90, 140, 255)),
                    StrokeKind::Inside,
                );
            }
        }

        // Crop overlay
        if let Some(c) = self.crop {
            let cr = Rect::from_min_max(to_screen(c.min), to_screen(c.max));
            let dim = Color32::from_black_alpha(140);
            for r in [
                Rect::from_min_max(img_rect.min, pos2(img_rect.max.x, cr.min.y)),
                Rect::from_min_max(pos2(img_rect.min.x, cr.max.y), img_rect.max),
                Rect::from_min_max(pos2(img_rect.min.x, cr.min.y), pos2(cr.min.x, cr.max.y)),
                Rect::from_min_max(pos2(cr.max.x, cr.min.y), pos2(img_rect.max.x, cr.max.y)),
            ] {
                if r.is_positive() {
                    painter.rect_filled(r, 0.0, dim);
                }
            }
            painter.rect_stroke(
                cr,
                0.0,
                Stroke::new(1.5, Color32::WHITE),
                StrokeKind::Outside,
            );
            let size_text = format!("{} × {}", c.width().round(), c.height().round());
            if self.stage.is_some() {
                // Above the frame, or inside it when there is no room above. On its own dark
                // ground, so it can be read on the stage and on the picture.
                let label =
                    painter.layout_no_wrap(size_text, FontId::proportional(12.0), Color32::WHITE);
                let size = label.size() + vec2(8.0, 4.0);
                let above = cr.min.y - rect.min.y >= size.y + 4.0;
                let at = pos2(
                    cr.min.x,
                    if above {
                        cr.min.y - size.y - 4.0
                    } else {
                        cr.min.y + 4.0
                    },
                );
                painter.rect_filled(
                    Rect::from_min_size(at, size),
                    4.0,
                    Color32::from_black_alpha(170),
                );
                painter.galley(at + vec2(4.0, 2.0), label, Color32::WHITE);
            } else {
                let at = cr.left_top() + vec2(4.0, -4.0);
                painter.text(
                    at,
                    egui::Align2::LEFT_BOTTOM,
                    size_text,
                    FontId::proportional(12.0),
                    Color32::WHITE,
                );
            }
            if self.drag.is_none() {
                let (apply, cancel) = crop_bar(ui, rect, cr);
                if apply || ui.input(|i| i.key_pressed(Key::Enter)) {
                    self.apply_crop();
                } else if cancel || ui.input(|i| i.key_pressed(Key::Escape)) {
                    self.crop = None;
                }
            }
        }

        // Text being typed
        self.text_ui(ui, &to_screen, zoom, font);
    }

    /// Draws a shape while it is being drawn, moved or resized, looking as it will stay.
    /// `drawing` is the visible part of the picture while a new shape is drawn.
    #[allow(clippy::too_many_arguments)]
    fn paint_preview(
        &mut self,
        p: &egui::Painter,
        s: &Shape,
        to_screen: &dyn Fn(Pos2) -> Pos2,
        zoom: f32,
        font: &FontVec,
        drawing: Option<Rect>,
    ) {
        if let Some(shapes) = preview_shapes(s, to_screen, zoom) {
            p.extend(shapes);
            return;
        }
        let show = |tex: &TextureHandle, area: Rect| {
            let r = Rect::from_min_max(to_screen(area.min), to_screen(area.max));
            p.image(
                tex.id(),
                r,
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        };
        // Screen pixels per image pixel, never finer than the picture.
        let scale = (zoom * p.ctx().pixels_per_point()).min(1.0);
        if let Some(view) = drawing
            && matches!(s, Shape::Pen { pts, .. } | Shape::Highlight { pts, .. } if pts.len() > 1)
        {
            if self
                .live
                .as_ref()
                .is_none_or(|l| !l.stroke.continues(s, view, scale))
            {
                let Some(stroke) = doc::LiveStroke::new(s, view, scale) else {
                    return;
                };
                let blank = egui::ColorImage::filled(stroke.size(), Color32::TRANSPARENT);
                let tex = p
                    .ctx()
                    .load_texture("stroke", blank, TextureOptions::LINEAR);
                self.live = Some(Live { stroke, tex });
            }
            if let Some(l) = &mut self.live {
                if let Some((at, pixels)) = l.stroke.add(s) {
                    l.tex.set_partial(at, pixels, TextureOptions::LINEAR);
                }
                show(&l.tex, l.stroke.area());
            }
            return;
        }
        // A moved shape only shifts; one still being placed is drawn again when it changes.
        let moving = drawing.is_none();
        if self
            .patch
            .as_ref()
            .is_none_or(|c| c.scale != scale || (!moving && c.shape != *s))
        {
            let Some((img, area)) = doc::patch(s, font, scale) else {
                self.patch = None;
                return;
            };
            let tex = match self.patch.take() {
                Some(mut c) => {
                    c.tex.set(img, TextureOptions::LINEAR);
                    c.tex
                }
                None => p.ctx().load_texture("patch", img, TextureOptions::LINEAR),
            };
            self.patch = Some(Patch {
                shape: s.clone(),
                area,
                scale,
                tex,
            });
        }
        if let Some(c) = &self.patch
            && let (Some(now), Some(then)) = (anchor(s), anchor(&c.shape))
        {
            show(&c.tex, c.area.translate(now - then));
        }
    }

    fn start_text(&mut self, pos: Pos2, tip: Option<Pos2>, style: Style, replace: Option<usize>) {
        self.text = Some(TextState {
            pos,
            tip,
            text: String::new(),
            style,
            replace,
            focus: true,
        });
        self.selected = None;
        if replace.is_some() {
            self.skip = replace;
            self.tex_dirty = true;
        }
    }

    fn text_ui(
        &mut self,
        ui: &mut Ui,
        to_screen: &dyn Fn(Pos2) -> Pos2,
        zoom: f32,
        font: &FontVec,
    ) {
        let Some(t) = &mut self.text else { return };
        let px = t.style.font_px();
        let measure = doc::measure_text(font, px, if t.text.is_empty() { "M" } else { &t.text });
        let painter = ui.painter().clone();
        // New editor: Tab would move the keyboard to a button while the text stays open.
        let keep_tab = self.stage.is_some();
        if keep_tab {
            ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Tab));
        }
        let mut text_pos = t.pos;
        if let Some(tip) = t.tip {
            painter.extend(arrow_shapes(t.pos, tip, &t.style, to_screen, zoom));
            text_pos = doc::callout_text_rect(font, t.pos, tip, &t.text, &t.style).min;
        }
        let text_color = t.style.color;
        let tl = to_screen(text_pos);
        let size = measure * zoom + vec2(px * zoom * 1.5, 4.0);
        let edit_rect = Rect::from_min_size(tl, size);
        dashed_rect(
            &painter,
            edit_rect.expand(3.0),
            Color32::from_rgb(90, 140, 255),
        );

        // `consume_key` ignores Shift, so leave Shift+Enter alone: the text box turns it into a new line.
        let enter = ui
            .input_mut(|i| !i.modifiers.shift && i.consume_key(egui::Modifiers::NONE, Key::Enter));
        let esc = ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, Key::Escape));
        let edit = egui::TextEdit::multiline(&mut t.text)
            .font(annot_font(font, px * zoom))
            .text_color(text_color)
            .frame(egui::Frame::NONE)
            .margin(egui::Margin::ZERO)
            .desired_rows(1)
            .desired_width(size.x)
            .lock_focus(keep_tab)
            .id(Id::new("annot_text"));
        let r = ui.put(edit_rect, edit);
        if t.focus {
            r.request_focus();
            t.focus = false;
        }
        if enter || esc {
            self.commit_text();
        }
    }
}

/// "Crop" and "Cancel" in a capsule below the frame `cr`, kept inside the canvas `rect`.
/// Returns which of the two was clicked.
fn crop_bar(ui: &mut Ui, rect: Rect, cr: Rect) -> (bool, bool) {
    // The editor's style is in place, so this is its light or dark.
    let look = Look::new(ui.visuals().dark_mode);
    let crop = Button::new("Crop").tone(Tone::Blue).hint("Enter");
    let no = Button::new("Cancel").tone(Tone::Soft);
    let (crop_w, no_w) = (crop.size(ui).x, no.size(ui).x);
    let size = vec2(crop_w + no_w + 12.0, 42.0);
    let x = (cr.center().x - size.x / 2.0)
        .min(rect.max.x - 8.0 - size.x)
        .max(rect.min.x + 8.0);
    let y = (cr.max.y + 8.0)
        .min(rect.max.y - 8.0 - size.y)
        .max(rect.min.y + 8.0);
    let bar = Rect::from_min_size(pos2(x, y).round(), size);
    // Takes the presses between the buttons, so they do not start a new frame.
    control(ui, Id::new("crop_bar"), bar, false);
    look.capsule(ui.painter(), bar, bar.height() / 2.0);
    let at = |x: f32, w: f32| Rect::from_min_size(pos2(x, bar.min.y + 3.0), vec2(w, 36.0));
    let apply = crop.at(ui, &look, at(bar.min.x + 3.0, crop_w)).clicked();
    let cancel = no.at(ui, &look, at(bar.max.x - 3.0 - no_w, no_w)).clicked();
    (apply, cancel)
}

pub fn dashed_rect(p: &egui::Painter, r: Rect, color: Color32) {
    let pts = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    p.extend(egui::Shape::dashed_line(
        &pts,
        Stroke::new(1.2, color),
        5.0,
        4.0,
    ));
}

/// One dashed frame whose dashes alternate black and white, visible on light and dark pictures.
fn marquee_rect(p: &egui::Painter, r: Rect) {
    p.extend(marquee_shapes(r));
}

fn marquee_shapes(r: Rect) -> Vec<egui::Shape> {
    let pts = [
        r.left_top(),
        r.right_top(),
        r.right_bottom(),
        r.left_bottom(),
        r.left_top(),
    ];
    let mut v = egui::Shape::dashed_line(
        &pts,
        Stroke::new(1.5, Color32::from_black_alpha(220)),
        5.0,
        5.0,
    );
    v.extend(egui::Shape::dashed_line_with_offset(
        &pts,
        Stroke::new(1.5, Color32::WHITE),
        &[5.0],
        &[5.0],
        5.0,
    ));
    v
}

/// A line with round ends as one outline, so a see-through colour has no darker spots.
fn capsule(a: Pos2, b: Pos2, width: f32, color: Color32) -> egui::Shape {
    const HALF: usize = 24;
    let r = width / 2.0;
    let dir = (b - a).angle();
    let cap = |c: Pos2, from: f32| {
        (0..=HALF).map(move |i| {
            c + Vec2::angled(from + std::f32::consts::PI * i as f32 / HALF as f32) * r
        })
    };
    let quarter = std::f32::consts::FRAC_PI_2;
    let pts = cap(b, dir - quarter).chain(cap(a, dir + quarter)).collect();
    egui::Shape::convex_polygon(pts, color, Stroke::NONE)
}

fn arrow_shapes(
    a: Pos2,
    b: Pos2,
    style: &Style,
    to_screen: &dyn Fn(Pos2) -> Pos2,
    zoom: f32,
) -> Vec<egui::Shape> {
    let (end, head) = doc::arrow_geometry(a, b, style);
    let line_w = doc::arrow_dims(style).0;
    vec![
        capsule(
            to_screen(a),
            to_screen(end),
            (line_w * zoom).max(1.0),
            style.color,
        ),
        egui::Shape::convex_polygon(
            head.iter().map(|q| to_screen(*q)).collect(),
            style.color,
            Stroke::NONE,
        ),
    ]
}

/// The shapes egui can draw with the outline of the final picture. `None` for the others,
/// which are shown as a patch of that picture: egui's joins, ends and letters differ.
fn preview_shapes(
    s: &Shape,
    to_screen: &dyn Fn(Pos2) -> Pos2,
    zoom: f32,
) -> Option<Vec<egui::Shape>> {
    let width = |st: &Style| (st.width * zoom).max(1.0);
    Some(match s {
        Shape::Arrow { a, b, style } => arrow_shapes(*a, *b, style, to_screen, zoom),
        Shape::Line { a, b, style } => vec![capsule(
            to_screen(*a),
            to_screen(*b),
            width(style),
            style.color,
        )],
        Shape::Rect { a, b, style } => vec![egui::Shape::rect_stroke(
            Rect::from_two_pos(to_screen(*a), to_screen(*b)),
            0.0,
            Stroke::new(width(style), style.color),
            StrokeKind::Middle,
        )],
        Shape::Ellipse { a, b, style } => {
            // Not `Shape::ellipse_stroke`: egui puts that stroke outside the outline.
            const POINTS: usize = 180;
            let r = Rect::from_two_pos(to_screen(*a), to_screen(*b));
            let (c, h) = (r.center(), r.size() / 2.0);
            let pts = (0..POINTS)
                .map(|i| {
                    let (sin, cos) = (std::f32::consts::TAU * i as f32 / POINTS as f32).sin_cos();
                    c + vec2(h.x * cos, h.y * sin)
                })
                .collect();
            vec![egui::Shape::closed_line(
                pts,
                Stroke::new(width(style), style.color),
            )]
        }
        Shape::Blur { a, b } => {
            let r = Rect::from_two_pos(to_screen(*a), to_screen(*b));
            let mut v = vec![egui::Shape::rect_filled(
                r,
                0.0,
                Color32::from_white_alpha(30),
            )];
            v.extend(marquee_shapes(r));
            v
        }
        // A stroke of two points (the straight highlighter) is one outline.
        Shape::Pen { pts, style } => match pts[..] {
            [a, b] => vec![capsule(
                to_screen(a),
                to_screen(b),
                width(style),
                style.color,
            )],
            _ => return None,
        },
        Shape::Highlight { pts, style } => match pts[..] {
            [a, b] if a != b => {
                let (a, b) = (to_screen(a), to_screen(b));
                let n = (b - a).normalized().rot90() * (doc::highlight_width(style) * zoom / 2.0);
                let c = style.color;
                let color =
                    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), doc::HIGHLIGHT_ALPHA);
                vec![egui::Shape::convex_polygon(
                    vec![a + n, b + n, b - n, a - n],
                    color,
                    Stroke::NONE,
                )]
            }
            _ => return None,
        },
        Shape::Text { .. } | Shape::Callout { .. } | Shape::Step { .. } => return None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: Vec2 = vec2(1512.0, 944.0);
    const PICTURE: Vec2 = vec2(900.0, 600.0);

    /// The box around the pixels of a picture that are clearly not `ground`.
    fn ink(w: usize, h: usize, differs: impl Fn(usize, usize) -> bool) -> Rect {
        let mut r = Rect::NOTHING;
        for y in 0..h {
            for x in (0..w).filter(|x| differs(*x, y)) {
                r.extend_with(pos2(x as f32, y as f32));
                r.extend_with(pos2(x as f32 + 1.0, y as f32 + 1.0));
            }
        }
        r
    }

    /// The box around what the drag preview shows, in image pixels.
    fn preview_extent(s: &Shape, font: &FontVec) -> Rect {
        let Some(shapes) = preview_shapes(s, &|p| p, 1.0) else {
            let (img, area) = doc::patch(s, font, 1.0).unwrap();
            let [w, h] = img.resolution();
            return ink(w, h, |x, y| img.pixels()[y * w + x].a() > 80)
                .translate(area.min.to_vec2());
        };
        let options = egui::epaint::TessellationOptions {
            feathering: false,
            coarse_tessellation_culling: false,
            round_line_segments_to_pixels: false,
            round_rects_to_pixels: false,
            ..Default::default()
        };
        let mut t = egui::epaint::Tessellator::new(1.0, options, [1, 1], Vec::new());
        let mut mesh = egui::Mesh::default();
        shapes
            .into_iter()
            .for_each(|s| t.tessellate_shape(s, &mut mesh));
        mesh.calc_bounds()
    }

    #[test]
    fn preview_and_frame_match_the_final_picture() {
        let (font, _) = doc::load_font();
        let ground = image::Rgba([128, 128, 128, 255]);
        let base = Arc::new(image::RgbaImage::from_pixel(
            PICTURE.x as u32,
            PICTURE.y as u32,
            ground,
        ));
        for width in [2.0, 40.0] {
            let style = Style {
                color: Color32::BLACK,
                width,
            };
            let (a, b) = (pos2(320.0, 230.0), pos2(560.0, 370.0));
            let pts = vec![a, pos2(400.0, 240.0), pos2(480.0, 300.0), b];
            let shapes = [
                Shape::Arrow { a, b, style },
                Shape::Line { a, b, style },
                Shape::Line {
                    a,
                    b: pos2(560.0, 230.0),
                    style,
                },
                Shape::Rect { a, b, style },
                Shape::Ellipse { a, b, style },
                Shape::Pen {
                    pts: pts.clone(),
                    style,
                },
                Shape::Pen {
                    pts: vec![a],
                    style,
                },
                Shape::Highlight { pts, style },
                Shape::Highlight {
                    pts: vec![a, pos2(560.0, 230.0)],
                    style,
                },
                Shape::Highlight {
                    pts: vec![a],
                    style,
                },
                Shape::Step {
                    pos: a,
                    n: 12,
                    style,
                },
                Shape::Text {
                    pos: a,
                    text: "Ag j\nsecond".into(),
                    style,
                },
                Shape::Callout {
                    tip: b,
                    pos: a,
                    text: "Go".into(),
                    style,
                },
            ];
            for s in shapes {
                let out = doc::render(
                    &Doc {
                        base: base.clone(),
                        shapes: vec![s.clone()],
                    },
                    &font,
                    None,
                );
                let drawn = ink(out.width() as usize, out.height() as usize, |x, y| {
                    let p = out.get_pixel(x as u32, y as u32);
                    (0..3).any(|k| p[k].abs_diff(ground[k]) > 40)
                });
                for (what, got) in [
                    ("preview", preview_extent(&s, &font)),
                    ("frame", s.bounds(&font)),
                ] {
                    let off = (got.min - drawn.min).abs().max((got.max - drawn.max).abs());
                    assert!(
                        off.max_elem() <= 1.5,
                        "{what} of {s:?}: {got:?}, final picture {drawn:?}"
                    );
                }
            }
        }
    }

    fn editor() -> Editor {
        Editor::new(image::RgbaImage::new(100, 100), "test".into(), 1.0)
    }

    fn red(width: f32) -> Style {
        Style {
            color: Color32::RED,
            width,
        }
    }

    fn line() -> Shape {
        Shape::Line {
            a: pos2(10.0, 10.0),
            b: pos2(90.0, 90.0),
            style: red(2.0),
        }
    }

    fn widths(ed: &Editor) -> Vec<f32> {
        let shapes = ed.doc.shapes.iter();
        shapes.map(|s| s.style().unwrap().width).collect()
    }

    #[test]
    fn one_slider_drag_is_one_undo_step() {
        let mut ed = editor();
        ed.add_shape(line());
        for w in [3.0, 4.0, 5.0] {
            ed.restyle_selected(red(w));
        }
        ed.end_restyle();
        for w in [6.0, 7.0] {
            ed.restyle_selected(red(w));
        }
        ed.undo();
        assert_eq!(widths(&ed), [5.0]);
        ed.undo();
        assert_eq!(widths(&ed), [2.0]);
        ed.undo();
        assert_eq!(widths(&ed), [0.0; 0]);
    }

    #[test]
    fn a_new_selection_or_undo_starts_a_new_restyle_step() {
        let mut ed = editor();
        ed.add_shape(line());
        ed.add_shape(line());
        ed.restyle_selected(red(3.0));
        ed.selected = Some(0);
        ed.restyle_selected(red(4.0));
        ed.undo();
        assert_eq!(widths(&ed), [2.0, 3.0]);

        // Without a release in between.
        ed.selected = Some(0);
        ed.restyle_selected(red(5.0));
        ed.undo();
        ed.redo();
        ed.selected = Some(0);
        ed.restyle_selected(red(6.0));
        ed.undo();
        assert_eq!(widths(&ed), [5.0, 3.0]);
    }

    #[test]
    fn only_the_crop_tool_keeps_the_crop_frame() {
        let mut ed = editor();
        let frame = Rect::from_min_max(pos2(10.0, 10.0), pos2(50.0, 50.0));
        ed.crop = Some(frame);
        ed.switch_tool(Tool::Crop);
        assert_eq!(ed.crop, Some(frame));
        ed.drag = Some(Drag::Crop { start: frame.min });
        ed.switch_tool(Tool::Arrow);
        assert_eq!(ed.crop, None);
        assert!(!ed.is_busy());
    }

    #[test]
    fn a_picture_that_fits_is_shown_at_its_size() {
        let (size, flush) = window_for(vec2(900.0, 500.0), SCREEN);
        assert_eq!(size, vec2(900.0, 624.0));
        assert!(flush);
    }

    #[test]
    fn a_big_picture_takes_three_quarters_of_the_screen() {
        let (size, flush) = window_for(vec2(3024.0, 1964.0), SCREEN);
        assert!(flush);
        assert!(
            size.x <= SCREEN.x * 0.75 + 0.5 && size.y <= SCREEN.y * 0.75 + 0.5,
            "{size:?}"
        );
        let shape = (size.y - TOP_BAR_H - BOTTOM_STRIP_H) / size.x;
        assert!((shape - 1964.0 / 3024.0).abs() < 0.002, "{size:?}");
    }

    #[test]
    fn a_picture_is_as_large_in_points_as_where_it_was_taken() {
        // The same 900 x 500 point area from a 1x and a 2x screen; the screen it is shown on
        // has no say in it.
        let one = natural_size([900, 500], 1.0);
        assert_eq!(one, natural_size([1800, 1000], 2.0));
        assert_eq!(window_for(one, SCREEN), (vec2(900.0, 624.0), true));
    }

    #[test]
    fn small_tall_and_wide_pictures_get_the_smallest_window() {
        assert_eq!(window_for(vec2(200.0, 120.0), SCREEN), (MIN_WINDOW, false));
        let (tall, flush) = window_for(vec2(400.0, 3000.0), SCREEN);
        assert_eq!((tall, flush), (vec2(772.0, 708.0), false));
        let (wide, flush) = window_for(vec2(3000.0, 150.0), SCREEN);
        assert_eq!((wide, flush), (vec2(1134.0, 360.0), false));
    }
}
