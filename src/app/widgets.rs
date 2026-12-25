//! The shared look and widgets of the new design, for every window of the app. All are free
//! functions; what has to last from frame to frame lives in egui's context data, so there is
//! nothing to set up or to store.
//!
//! A window draws between `let look = begin_style(ui, dark);` and `end_style(ui.ctx());`,
//! and does not show another window in between. The fonts come with the app's own setup
//! (`theme::setup_style`) and hold for every window, so there is nothing to load.
//!
//! - `begin_style`, `end_style`: the light or dark egui style while one window draws
//! - `system_dark`: whether to draw dark (the choice in Settings, else the system)
//! - `Look`, `ACCENT`, `font`, `family`: colours and fonts
//! - `keyboard`, `focus_ring`: the outline that shows only while Tab is used
//! - `control`: an area that reacts to clicks and never moves the window
//! - `feedback`: the shade under the pointer and while pressed
//! - `text_at`, `text_width`: centred text, and the width of a line
//! - `drag_area`: the free part of a top bar, which moves the window
//! - `Glyph`, `paint_icon`, `forget_icons`: SVG path icons (`CAMERA`, `MORE`, `CHEVRON`, `CHECK`)
//! - `icon_control`: a bare icon button inside a capsule
//! - `round_button`: a raised round icon button
//! - `text_capsule`: a capsule with a text button in it ("Save", "Copy")
//! - `Button`, `Tone`: buttons with text, or icon and text
//! - `raised`: the raised card of the start window
//! - `menu`, `row`, `check_row`, `separator`: popup menus
//! - `switch`: on or off

use super::vector_icons::Icons;
use super::*;
use egui::epaint::Shadow;
use egui::{Popup, PopupCloseBehavior, Response};
use std::sync::PoisonError;

pub(crate) use super::editor_style::{ACCENT, Look, family, font};
pub(crate) use super::vector_icons::Glyph;

pub(crate) const CAMERA: Glyph = Glyph::line(
    "M4.5 6h2l1.2-1.8h4.6L13.5 6h2A1.5 1.5 0 0 1 17 7.5v7a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 3 14.5v-7A1.5 1.5 0 0 1 4.5 6zM10 8.3v5M7.5 10.8h5",
    20.0,
    20.0,
    1.6,
);
pub(crate) const MORE: Glyph = Glyph::filled(
    "M2.3 10a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0-3.4 0zM8.3 10a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0-3.4 0zM14.3 10a1.7 1.7 0 1 0 3.4 0a1.7 1.7 0 1 0-3.4 0z",
    20.0,
    18.0,
);
pub(crate) const CHEVRON: Glyph = Glyph::line("M2 3.5 5 6.5 8 3.5", 10.0, 9.0, 1.8);
pub(crate) const CHECK: Glyph = Glyph::line("M2 6.5 4.8 9.2 10 3.2", 12.0, 11.0, 1.9);

// ---------------------------------------------------------------- style

/// Whether the system is set to dark, or what was chosen in Settings instead. The video
/// window, the capture overlay and the recording bar are dark whatever this says.
pub(crate) fn system_dark(_ctx: &egui::Context) -> bool {
    platform::system_is_dark()
}

/// The app's own style, as it was before the first `begin_style`.
fn base_style_id() -> Id {
    Id::new("dyo_base_style")
}

/// Puts the design's style in place for the window that draws now: for `ui`, its popups,
/// tooltips and dialogs. `end_style` takes it back, so other windows keep the app's own.
pub(crate) fn begin_style(ui: &mut Ui, dark: bool) -> Look {
    keyboard(ui);
    let look = Look::new(dark);
    let ctx = ui.ctx().clone();
    let base = ctx
        .data(|d| d.get_temp::<Arc<egui::Style>>(base_style_id()))
        .unwrap_or_else(|| {
            let base = ctx.style_of(egui::Theme::Dark);
            ctx.data_mut(|d| d.insert_temp(base_style_id(), base.clone()));
            base
        });
    let id = Id::new(("dyo_style", dark));
    let style = ctx
        .data(|d| d.get_temp::<Arc<egui::Style>>(id))
        .unwrap_or_else(|| {
            let style = Arc::new(look.style(&base));
            ctx.data_mut(|d| d.insert_temp(id, style.clone()));
            style
        });
    // Both of egui's themes: on Linux the context's theme follows the system.
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style.clone());
    ui.set_style(style);
    look
}

pub(crate) fn end_style(ctx: &egui::Context) {
    if let Some(base) = ctx.data(|d| d.get_temp::<Arc<egui::Style>>(base_style_id())) {
        ctx.set_style_of(egui::Theme::Dark, base.clone());
        ctx.set_style_of(egui::Theme::Light, base);
    }
}

// ---------------------------------------------------------------- keyboard focus

/// Whether the keyboard is moving the focus in this window (Tab), so it is drawn. A press
/// of the pointer ends that. Reads this frame's events; asking again changes nothing.
pub(crate) fn keyboard(ui: &Ui) -> bool {
    keyboard_in(ui.ctx())
}

fn keyboard_in(ctx: &egui::Context) -> bool {
    let id = Id::new(("dyo_keyboard", ctx.viewport_id()));
    let (tab, press) = ctx.input(|i| {
        let tab = i.events.iter().any(|e| {
            matches!(
                e,
                egui::Event::Key {
                    key: Key::Tab,
                    pressed: true,
                    ..
                }
            )
        });
        (tab, i.pointer.any_pressed())
    });
    ctx.data_mut(|d| {
        let on = d.get_temp_mut_or_default::<bool>(id);
        *on = (*on || tab) && !press;
        *on
    })
}

/// The blue (or light) outline of the control the keyboard is on.
pub(crate) fn focus_ring(p: &egui::Painter, look: &Look, r: Rect, radius: f32, resp: &Response) {
    // Asked first, so the keys are seen also while nothing has the focus.
    if keyboard_in(p.ctx()) && resp.has_focus() {
        p.rect_stroke(
            r.expand(2.0),
            radius + 2.0,
            Stroke::new(3.0, look.ring),
            StrokeKind::Outside,
        );
    }
}

// ---------------------------------------------------------------- basics

/// An area that reacts to clicks. It also takes drags, so that a press on it, also on a
/// disabled one, never moves the window. `id` must be unique in the window, for example
/// `Id::new(("video", "play"))`.
pub(crate) fn control(ui: &Ui, id: Id, r: Rect, enabled: bool) -> Response {
    let sense = if enabled {
        Sense::click_and_drag()
    } else {
        Sense::CLICK | Sense::DRAG
    };
    ui.interact(r, id, sense)
}

/// Lightens or darkens a control under the pointer.
pub(crate) fn feedback(p: &egui::Painter, look: &Look, r: Rect, radius: f32, resp: &Response) {
    if resp.is_pointer_button_down_on() {
        p.rect_filled(r, radius, look.pressed);
    } else if resp.hovered() {
        p.rect_filled(r, radius, look.hover);
    }
}

pub(crate) fn text_at(
    p: &egui::Painter,
    at: Pos2,
    text: impl ToString,
    font: FontId,
    color: Color32,
) {
    p.text(at, Align2::CENTER_CENTER, text, font, color);
}

pub(crate) fn text_width(p: &egui::Painter, text: &str, font: FontId) -> f32 {
    p.layout_no_wrap(text.to_string(), font, Color32::WHITE)
        .size()
        .x
}

/// The part of a top bar that moves the window, like a title bar; true on a double click.
/// Call it before the buttons in the bar, so they lie on top of it. One per `ui`.
/// Nothing on Linux, where the window's own title bar is above the bar: after a move started
/// from here egui never sees the button come up, and the next drag is lost.
pub(crate) fn drag_area(ui: &Ui, r: Rect) -> bool {
    if cfg!(target_os = "linux") {
        return false;
    }
    let resp = ui.interact(r, ui.id().with("dyo_drag_area"), Sense::CLICK | Sense::DRAG);
    if resp.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    resp.double_clicked()
}

// ---------------------------------------------------------------- icons

fn icons_id() -> Id {
    Id::new("dyo_icons")
}

/// Paints `glyph` in `color`, centred on `center`.
pub(crate) fn paint_icon(p: &egui::Painter, center: Pos2, glyph: &Glyph, color: Color32) {
    // Taken out of the context data first: loading a texture locks the context again.
    let icons = p.ctx().data_mut(|d| {
        d.get_temp_mut_or_default::<Arc<Mutex<Icons>>>(icons_id())
            .clone()
    });
    icons
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .paint(p, center, glyph, color);
}

/// Drops the icon textures, so they are sent to the graphics card again.
pub(crate) fn forget_icons(ctx: &egui::Context) {
    let old = ctx.data_mut(|d| d.remove_temp::<Arc<Mutex<Icons>>>(icons_id()));
    drop(old);
}

// ---------------------------------------------------------------- buttons

/// A borderless icon button inside a capsule or the tool pill.
pub(crate) fn icon_control(
    ui: &mut Ui,
    look: &Look,
    id: Id,
    r: Rect,
    glyph: &Glyph,
    color: Color32,
    enabled: bool,
) -> Response {
    let resp = control(ui, id, r, enabled);
    let p = ui.painter().clone();
    let radius = r.height() / 2.0;
    if enabled {
        feedback(&p, look, r, radius, &resp);
        focus_ring(&p, look, r, radius, &resp);
    }
    paint_icon(&p, r.center(), glyph, color);
    resp
}

/// A round button with a background of its own.
pub(crate) fn round_button(
    ui: &mut Ui,
    look: &Look,
    id: Id,
    r: Rect,
    glyph: &Glyph,
    enabled: bool,
) -> Response {
    look.capsule(ui.painter(), r, r.height() / 2.0);
    let color = if enabled { look.fg } else { look.disabled };
    icon_control(ui, look, id, r, glyph, color, enabled)
}

/// "Save" and "Copy": a capsule, 36 points high, with a borderless button in it.
pub(crate) fn text_capsule(
    ui: &mut Ui,
    look: &Look,
    id: Id,
    label: &str,
    capsule: Rect,
) -> Response {
    control(ui, id.with("capsule"), capsule, false);
    look.capsule(ui.painter(), capsule, 18.0);
    let r = capsule.shrink(3.0);
    let resp = control(ui, id, r, true);
    let p = ui.painter();
    feedback(p, look, r, 15.0, &resp);
    focus_ring(p, look, r, 15.0, &resp);
    text_at(p, r.center(), label, font(13.0, 510), look.fg);
    resp
}

/// The raised card of the start window: its tiles and its buttons.
pub(crate) fn raised(p: &egui::Painter, look: &Look, r: Rect, radius: f32) {
    let shadow = Shadow {
        offset: [0, 1],
        blur: 4,
        spread: 0,
        color: look.drop,
    };
    p.add(shadow.as_shape(r, radius));
    if look.dark {
        p.rect_filled(r, radius, look.card);
        p.rect_stroke(
            r,
            radius,
            Stroke::new(0.5, Color32::from_white_alpha(36)),
            StrokeKind::Inside,
        );
        top_shine(p, r, radius, 56);
    } else {
        // 80% white over the window, mixed here so the shadow does not show through.
        p.rect_filled(r, radius, Color32::from_rgb(252, 252, 253));
        p.rect_stroke(
            r,
            radius,
            Stroke::new(0.5, Color32::from_black_alpha(26)),
            StrokeKind::Outside,
        );
        p.rect_stroke(
            r,
            radius,
            Stroke::new(0.5, Color32::WHITE),
            StrokeKind::Inside,
        );
    }
}

/// The thin light line inside the upper edge of a button.
fn top_shine(p: &egui::Painter, r: Rect, radius: f32, alpha: u8) {
    let top = Rect::from_min_size(r.min, vec2(r.width(), radius / 2.0));
    let line = Stroke::new(0.5, Color32::from_white_alpha(alpha));
    p.with_clip_rect(top)
        .rect_stroke(r, radius, line, StrokeKind::Inside);
}

/// The background of a `Button`.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum Tone {
    /// The capsule of the editor's bars.
    #[default]
    Neutral,
    /// A button on a window's background, as on the start window.
    Card,
    /// A flat see-through fill, as in the recording bar.
    Soft,
    /// The main action.
    Blue,
    /// Recording.
    Red,
}

/// A button 36 points high with a text, an icon or both, and if wanted a dim hint behind the
/// text (a shortcut). `Button::new("Stop").tone(Tone::Red).at(ui, &look, r)`.
#[must_use = "call show or at"]
pub(crate) struct Button<'a> {
    label: &'a str,
    tone: Tone,
    icon: Option<&'a Glyph>,
    hint: Option<&'a str>,
    padding: f32,
    enabled: bool,
    id: Option<Id>,
}

impl<'a> Button<'a> {
    const HEIGHT: f32 = 36.0;
    const ICON_GAP: f32 = 8.0;
    const HINT_GAP: f32 = 10.0;

    pub fn new(label: &'a str) -> Self {
        Self {
            label,
            tone: Tone::Neutral,
            icon: None,
            hint: None,
            padding: 16.0,
            enabled: true,
            id: None,
        }
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn icon(mut self, icon: &'a Glyph) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn hint(mut self, hint: &'a str) -> Self {
        self.hint = Some(hint);
        self
    }

    /// Room left and right of the content, 16 points without this.
    pub fn padding(mut self, padding: f32) -> Self {
        self.padding = padding;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    /// Needed for `at` when two buttons of one `ui` have the same label.
    pub fn id(mut self, id: Id) -> Self {
        self.id = Some(id);
        self
    }

    fn font(&self) -> FontId {
        let strong = matches!(self.tone, Tone::Soft | Tone::Blue | Tone::Red);
        font(13.0, if strong { 600 } else { 510 })
    }

    fn content_width(&self, p: &egui::Painter) -> f32 {
        let text = if self.label.is_empty() {
            0.0
        } else {
            text_width(p, self.label, self.font())
        };
        let icon = self.icon.map_or(0.0, |g| {
            g.size
                + if self.label.is_empty() {
                    0.0
                } else {
                    Self::ICON_GAP
                }
        });
        let hint = self
            .hint
            .map_or(0.0, |h| Self::HINT_GAP + text_width(p, h, font(13.0, 400)));
        icon + text + hint
    }

    /// The size `show` takes; an icon alone makes a round button.
    pub fn size(&self, ui: &Ui) -> Vec2 {
        let width = if self.label.is_empty() && self.hint.is_none() {
            Self::HEIGHT
        } else {
            (self.content_width(ui.painter()) + 2.0 * self.padding).round()
        };
        vec2(width, Self::HEIGHT)
    }

    /// Lays the button out as the next widget of `ui`.
    #[cfg(test)]
    pub fn show(mut self, ui: &mut Ui, look: &Look) -> Response {
        let (auto, r) = ui.allocate_space(self.size(ui));
        self.id.get_or_insert(auto);
        self.at(ui, look, r)
    }

    /// Draws the button into `r`.
    pub fn at(self, ui: &mut Ui, look: &Look, r: Rect) -> Response {
        let id = self
            .id
            .unwrap_or_else(|| ui.id().with(("dyo_button", self.label)));
        // A disabled one only takes drags: no click, no focus, and the window stays.
        let resp = if self.enabled {
            control(ui, id, r, true)
        } else {
            ui.interact(r, id, Sense::DRAG)
        };
        let radius = r.height() / 2.0;
        let solid = matches!(self.tone, Tone::Blue | Tone::Red);
        let mut p = ui.painter().clone();
        if solid && !self.enabled {
            p.multiply_opacity(0.4);
        }
        match self.tone {
            Tone::Neutral => look.capsule(&p, r, radius),
            Tone::Card => raised(&p, look, r, radius),
            Tone::Soft => {
                let fill = if look.dark {
                    Color32::from_white_alpha(36)
                } else {
                    Color32::from_black_alpha(17)
                };
                p.rect_filled(r, radius, fill);
            }
            Tone::Blue => {
                p.rect_filled(r, radius, ACCENT);
                top_shine(&p, r, radius, 115);
            }
            Tone::Red => {
                p.rect_filled(r, radius, Color32::from_rgb(0xd9, 0x24, 0x1b));
                top_shine(&p, r, radius, 102);
            }
        }
        if self.enabled {
            feedback(&p, look, r, radius, &resp);
            focus_ring(&p, look, r, radius, &resp);
        }
        let (fg, dim) = match (solid, self.enabled) {
            (true, _) => (Color32::WHITE, Color32::WHITE),
            (false, true) => (look.fg, look.dim),
            (false, false) => (look.disabled, look.disabled),
        };
        let cy = r.center().y;
        let mut x = r.center().x - self.content_width(&p) / 2.0;
        if let Some(g) = self.icon {
            paint_icon(&p, pos2(x + g.size / 2.0, cy), g, fg);
            x += g.size + Self::ICON_GAP;
        }
        if !self.label.is_empty() {
            x = p
                .text(
                    pos2(x, cy),
                    Align2::LEFT_CENTER,
                    self.label,
                    self.font(),
                    fg,
                )
                .max
                .x;
        }
        if let Some(hint) = self.hint {
            p.text(
                pos2(x + Self::HINT_GAP, cy),
                Align2::LEFT_CENTER,
                hint,
                font(13.0, 400),
                dim,
            );
        }
        resp
    }
}

// ---------------------------------------------------------------- menus

/// Set when a menu was opened with the keyboard: its first row takes the focus.
fn focus_menu_id(ctx: &egui::Context) -> Id {
    Id::new(("dyo_focus_menu", ctx.viewport_id()))
}

/// Opens or closes a menu of `width` at `button` and draws it at `anchor`; `rows` adds
/// `row`, `check_row` and `separator`.
pub(crate) fn menu(
    look: &Look,
    button: &Response,
    anchor: Rect,
    align: egui::RectAlign,
    width: f32,
    rows: impl FnOnce(&mut Ui),
) {
    if button.clicked() && keyboard_in(&button.ctx) {
        let id = focus_menu_id(&button.ctx);
        button.ctx.data_mut(|d| d.insert_temp(id, true));
    }
    Popup::from_toggle_button_response(button)
        .anchor(anchor)
        .align(align)
        .gap(8.0)
        .close_behavior(PopupCloseBehavior::CloseOnClick)
        .frame(look.popup_frame(18, 6))
        .show(|ui| {
            ui.set_width(width);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            rows(ui);
        });
}

/// A menu line with its label, and the colours for what stands at its right end.
fn menu_line(ui: &mut Ui, look: &Look, label: &str) -> (Rect, Response, Color32, Color32) {
    let (r, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::click());
    let id = focus_menu_id(ui.ctx());
    if ui.ctx().data_mut(|d| d.remove_temp::<bool>(id)).is_some() {
        resp.request_focus();
    }
    let on = resp.hovered() || (keyboard(ui) && resp.has_focus());
    let p = ui.painter();
    if on {
        p.rect_filled(r, 12.0, ACCENT);
    }
    let (fg, dim) = if on {
        (Color32::WHITE, Color32::WHITE)
    } else {
        (look.fg, look.dim)
    };
    p.text(
        pos2(r.min.x + 12.0, r.center().y),
        Align2::LEFT_CENTER,
        label,
        font(13.0, 400),
        fg,
    );
    (r, resp, fg, dim)
}

/// One line of a menu, blue under the pointer or the keyboard; true when chosen.
pub(crate) fn row(ui: &mut Ui, look: &Look, label: &str, key: &str) -> bool {
    let (r, resp, _, dim) = menu_line(ui, look, label);
    ui.painter().text(
        pos2(r.max.x - 12.0, r.center().y),
        Align2::RIGHT_CENTER,
        key,
        font(13.0, 400),
        dim,
    );
    resp.clicked()
}

/// A `row` with a check mark at its right end while `checked`.
pub(crate) fn check_row(ui: &mut Ui, look: &Look, label: &str, checked: bool) -> bool {
    let (r, resp, fg, _) = menu_line(ui, look, label);
    if checked {
        paint_icon(
            ui.painter(),
            pos2(r.max.x - 12.0 - CHECK.size / 2.0, r.center().y),
            &CHECK,
            fg,
        );
    }
    resp.clicked()
}

/// The line between two groups of a menu.
pub(crate) fn separator(ui: &mut Ui, look: &Look) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 11.0), Sense::hover());
    ui.painter().rect_filled(
        Rect::from_center_size(r.center(), vec2(r.width() - 24.0, 1.0)),
        0.0,
        look.hair,
    );
}

// ---------------------------------------------------------------- switch

/// An on/off switch; the response is `changed` when it was flipped.
pub(crate) fn switch(ui: &mut Ui, look: &Look, on: &mut bool) -> Response {
    let (r, mut resp) = ui.allocate_exact_size(vec2(38.0, 22.0), Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let p = ui.painter();
    let off = if look.dark {
        Color32::from_rgb(0x55, 0x57, 0x5e)
    } else {
        Color32::from_rgb(0xc9, 0xcc, 0xd2)
    };
    p.rect_filled(r, 11.0, if *on { ACCENT } else { off });
    feedback(p, look, r, 11.0, &resp);
    focus_ring(p, look, r, 11.0, &resp);
    let left = r.min.x + if *on { 14.0 } else { 2.0 };
    let knob = Rect::from_min_size(pos2(left, r.min.y + 2.0), vec2(22.0, 18.0));
    let shadow = Shadow {
        offset: [0, 1],
        blur: 2,
        spread: 0,
        color: Color32::from_black_alpha(64),
    };
    p.add(shadow.as_shape(knob, 9.0));
    p.rect_filled(knob, 9.0, Color32::WHITE);
    resp
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every part once, on a context without a window: context data and texture loading
    /// lock the context, and a lock taken twice would hang here.
    #[test]
    fn every_widget_draws() {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        super::super::editor_style::add_fonts(&mut fonts);
        ctx.set_fonts(fonts);
        let before = ctx.style_of(egui::Theme::Dark);
        for dark in [false, true] {
            let output = ctx.run_ui(Default::default(), |ui| {
                let look = begin_style(ui, dark);
                let r = Rect::from_min_size(pos2(10.0, 10.0), vec2(80.0, 36.0));
                drag_area(ui, r);
                round_button(ui, &look, Id::new("round"), r, &MORE, true);
                text_capsule(ui, &look, Id::new("save"), "Save", r);
                for tone in [Tone::Neutral, Tone::Card, Tone::Soft, Tone::Blue, Tone::Red] {
                    Button::new("Stop")
                        .tone(tone)
                        .icon(&CAMERA)
                        .hint("⌘2")
                        .show(ui, &look);
                }
                Button::new("")
                    .icon(&CHEVRON)
                    .enabled(false)
                    .show(ui, &look);
                switch(ui, &look, &mut true);
                row(ui, &look, "Row", "");
                check_row(ui, &look, "Checked", true);
                separator(ui, &look);
                forget_icons(ui.ctx());
                end_style(ui.ctx());
            });
            output.drop_without_applying_deltas();
            assert!(Arc::ptr_eq(&before, &ctx.style_of(egui::Theme::Dark)));
        }
    }
}
