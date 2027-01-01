//! The look of the settings window: a header with the tab's name and the four tabs, and
//! under it grouped rows that scroll, light or dark as the system is set or as chosen here.
//! Sizes and colours are those of the design. Linux has the window's own title bar above,
//! which names the tab, and none of the macOS permissions. The state is in `prefs.rs`.

use super::*;
use crate::app::widgets::{self, Glyph, Look};
use crate::settings::{Appearance, key_symbol};
use egui::epaint::Shadow;
use egui::scroll_area::ScrollSource;
use egui::text::{LayoutJob, TextWrapping};
use egui::{
    Align2, Color32, CornerRadius, Event, EventFilter, FontId, Frame, Galley, Id, Modifiers,
    Painter, Popup, PopupCloseBehavior, Pos2, Rect, RectAlign, Response, Sense, Shape, Stroke,
    StrokeKind, TextFormat, UiBuilder, pos2,
};
use std::sync::Arc;

pub(super) const WIN_W: f32 = 480.0;
/// The title, then the tabs, then the gap above the body.
const HEADER_H: f32 = TITLE_H + TABS_H + 16.0;
/// Linux: the window's title bar names the tab, so there is only room above the tabs.
const TITLE_H: f32 = if cfg!(target_os = "macos") {
    48.0
} else {
    10.0
};
const TABS_H: f32 = 62.0;
const TAB_W: f32 = 98.0;
/// The height of the window, the same for every tab; a taller tab scrolls below the header.
/// macOS needs more: there General has the Permissions card too.
pub(super) const WINDOW_H: f32 = if cfg!(target_os = "macos") {
    640.0
} else {
    600.0
};
const PAD_X: f32 = 22.0;
const CARD_W: f32 = WIN_W - 2.0 * PAD_X;
const ROW_H: f32 = 39.0;
/// A row with a second, small line under its label.
const TALL_ROW_H: f32 = 50.0;
/// A row with a small note and nothing else.
#[cfg(target_os = "linux")]
const NOTE_ROW_H: f32 = 30.0;
const HAIR: f32 = 0.5;
/// Height of buttons, popup buttons and keycaps.
const BUTTON_H: f32 = 26.0;
const SLIDER_W: f32 = 170.0;
/// The longest text a popup button shows, so that a long editor name stays clear of its label.
const POPUP_TEXT_W: f32 = 200.0;
/// The scroll bar ends this far above the window's bottom, clear of its round corner.
const BAR_END: f32 = 14.0;

const TABS: [Tab; 4] = [Tab::General, Tab::Screenshots, Tab::Video, Tab::About];

// ---------------------------------------------------------------- icons

const fn tab_icon(d: &'static str) -> Glyph {
    Glyph::line(d, 20.0, 23.0, 1.5)
}

const GEAR: Glyph = tab_icon(
    "M10 7.3a2.7 2.7 0 1 0 0 5.4 2.700 2.700 0 0 0 0-5.400zM8.600 2.800h2.800l.4 2 1.500.900 2-.700 1.400 2.400-1.600 1.400v1.700l1.600 1.400-1.400 2.400-2-.700-1.500.900-.4 2H8.600l-.4-2-1.500-.900-2 .7-1.400-2.400 1.600-1.400V9.300L3.300 7.900l1.400-2.400 2 .7 1.5-.9z",
);
const CAMERA: Glyph = tab_icon(
    "M4.5 6h2l1.2-1.8h4.6L13.5 6h2A1.5 1.5 0 0 1 17 7.5v7a1.5 1.5 0 0 1-1.5 1.5h-11A1.5 1.5 0 0 1 3 14.5v-7A1.5 1.5 0 0 1 4.5 6zM10 7.900a3 3 0 1 0 0 6 3 3 0 0 0 0-6z",
);
const MOVIE: Glyph = tab_icon(
    "M4 5.500h7A1.500 1.500 0 0 1 12.500 7v6a1.500 1.500 0 0 1-1.500 1.500H4A1.500 1.500 0 0 1 2.500 13V7A1.500 1.500 0 0 1 4 5.500zM12.500 9l5-2.500v7l-5-2.500",
);
const INFO: Glyph = tab_icon(
    "M10 3.200a6.800 6.800 0 1 0 0 13.600 6.800 6.800 0 0 0 0-13.600zM10 9.200v4M10 6.600h.1",
);
/// The two arrows of a popup button (the design's 10 x 12 box, in a square one).
const UP_DOWN: Glyph = Glyph::line(
    "M3.500 4.500 6 2l2.500 2.500M3.500 7.500 6 10l2.500-2.500",
    12.0,
    12.0,
    1.5,
);
const FOLDER: Glyph = Glyph::filled(
    "M2.500 14.500v-9A1.500 1.500 0 0 1 4 4h3.500l1.700 2H16a1.500 1.500 0 0 1 1.500 1.500v7A1.500 1.500 0 0 1 16 16H4a1.500 1.500 0 0 1-1.500-1.500z",
    20.0,
    18.0,
);
const CROSS: Glyph = Glyph::line("M3 3 9 9M9 3 3 9", 12.0, 10.0, 1.7);
/// The camera of the app icon, placed in the icon's 1024 box.
const APP_CAMERA: Glyph = Glyph::filled(
    "M296 362h92l38-58a48 48 0 0 1 40-22h92a48 48 0 0 1 40 22l38 58h92a72 72 0 0 1 72 72v232a72 72 0 0 1-72 72H296a72 72 0 0 1-72-72V434a72 72 0 0 1 72-72z",
    1024.0,
    136.0,
);

// ---------------------------------------------------------------- colours

#[derive(Clone, Copy)]
struct Colors {
    fg: Color32,
    dim: Color32,
    sub: Color32,
    link: Color32,
    /// `ok` and `warn` are the permissions' (macOS).
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    ok: Color32,
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    warn: Color32,
    /// The chosen tab.
    sel: Color32,
    sel_bg: Color32,
    window: Color32,
    card: Color32,
    card_edge: Color32,
    /// The capsule around the tabs.
    bar: Color32,
    hair: Color32,
    button: Color32,
    track: Color32,
    field: Color32,
    field_edge: Color32,
    key: Color32,
    key_ring: Color32,
    key_shadow: Color32,
}

fn black(a: f32) -> Color32 {
    Color32::from_black_alpha((a * 255.0).round() as u8)
}

fn white(a: f32) -> Color32 {
    Color32::from_white_alpha((a * 255.0).round() as u8)
}

impl Colors {
    fn new(dark: bool) -> Self {
        let rgb = Color32::from_rgb;
        if dark {
            Self {
                fg: rgb(0xf2, 0xf3, 0xf5),
                dim: rgb(0xa6, 0xa9, 0xb0),
                sub: rgb(0xc6, 0xc8, 0xce),
                link: rgb(0x86, 0xa4, 0xff),
                ok: rgb(0x4f, 0xd0, 0x7a),
                warn: rgb(0xf0, 0xb4, 0x5a),
                sel: rgb(0xa3, 0xb9, 0xff),
                sel_bg: Color32::from_rgba_unmultiplied(134, 164, 255, 46),
                window: rgb(0x1a, 0x1b, 0x1f),
                card: rgb(0x2a, 0x2b, 0x30),
                card_edge: white(0.10),
                bar: rgb(0x2a, 0x2b, 0x30),
                hair: white(0.16),
                button: white(0.11),
                track: white(0.26),
                field: rgb(0x1e, 0x1f, 0x23),
                field_edge: white(0.20),
                key: rgb(0x3d, 0x3f, 0x46),
                key_ring: white(0.18),
                key_shadow: black(0.5),
            }
        } else {
            Self {
                fg: rgb(0x1d, 0x1f, 0x24),
                dim: rgb(0x62, 0x66, 0x6e),
                sub: rgb(0x44, 0x48, 0x4f),
                link: rgb(0x25, 0x58, 0xd8),
                ok: rgb(0x1d, 0x7a, 0x3e),
                warn: rgb(0x8a, 0x53, 0x00),
                sel: rgb(0x20, 0x49, 0xb8),
                sel_bg: Color32::from_rgba_unmultiplied(47, 98, 228, 33),
                window: rgb(0xef, 0xf0, 0xf3),
                card: Color32::WHITE,
                card_edge: black(0.07),
                // 80% white over the window.
                bar: rgb(252, 252, 253),
                hair: black(0.13),
                button: black(0.065),
                track: rgb(0xd3, 0xd6, 0xdb),
                field: rgb(0xf3, 0xf4, 0xf6),
                field_edge: black(0.20),
                key: Color32::WHITE,
                key_ring: black(0.20),
                key_shadow: black(0.16),
            }
        }
    }
}

// ---------------------------------------------------------------- what every part needs

struct Page {
    look: Look,
    c: Colors,
    /// The app's fonts are loaded. A bare context (tests) has egui's own only.
    system_font: bool,
}

/// The rows of a card: a hairline lies between two of them.
struct Rows {
    count: usize,
    hair: Color32,
}

impl Rows {
    fn next(&mut self, ui: &mut Ui, height: f32) -> Rect {
        if self.count > 0 {
            let (_, r) = ui.allocate_space(vec2(WIN_W, HAIR));
            ui.painter()
                .rect_filled(r.shrink2(vec2(PAD_X + 16.0, 0.0)), 0.0, self.hair);
        }
        self.count += 1;
        let (_, r) = ui.allocate_space(vec2(WIN_W, height));
        r.shrink2(vec2(PAD_X, 0.0))
    }
}

/// Scrolls a control that Tab has just moved to into view. Only for the body's controls.
fn follow_focus(ui: &Ui, resp: &Response) {
    if resp.gained_focus() && widgets::keyboard(ui) {
        ui.scroll_to_rect(resp.rect.expand(8.0), None);
    }
}

impl Page {
    fn font(&self, size: f32, weight: u16) -> FontId {
        if self.system_font {
            widgets::font(size, weight)
        } else {
            FontId::proportional(size)
        }
    }

    /// A line of text, cut short with "…" when it is wider than `max_w`.
    fn line(
        &self,
        p: &Painter,
        text: &str,
        font: FontId,
        color: Color32,
        max_w: f32,
    ) -> Arc<Galley> {
        let mut job = LayoutJob::single_section(text.to_string(), TextFormat::simple(font, color));
        job.wrap = TextWrapping::truncate_at_width(max_w);
        p.layout_job(job)
    }

    fn width(&self, ui: &Ui, text: &str, weight: u16) -> f32 {
        widgets::text_width(ui.painter(), text, self.font(13.0, weight)).ceil()
    }

    /// Paints `text` to the right of `left`, centred on its height. Returns where it was painted.
    fn text(
        &self,
        ui: &Ui,
        left: Pos2,
        text: &str,
        font: FontId,
        color: Color32,
        max_w: f32,
    ) -> Rect {
        let galley = self.line(ui.painter(), text, font, color, max_w);
        let r = Rect::from_min_size(left - vec2(0.0, galley.size().y / 2.0), galley.size());
        ui.painter().galley(r.min, galley, color);
        r
    }

    /// The label of a row.
    fn label(&self, ui: &Ui, row: Rect, text: &str) -> Rect {
        self.text(
            ui,
            pos2(row.min.x + 16.0, row.center().y),
            text,
            self.font(13.0, 400),
            self.c.fg,
            row.width() - 32.0,
        )
    }

    /// The label of a tall row, with its small line.
    fn label_with_note(&self, ui: &Ui, row: Rect, text: &str, note: &str) {
        let (x, y) = (row.min.x + 16.0, row.center().y);
        self.text(
            ui,
            pos2(x, y - 8.5),
            text,
            self.font(13.0, 400),
            self.c.fg,
            row.width() - 32.0,
        );
        self.text(
            ui,
            pos2(x, y + 9.0),
            note,
            self.font(12.0, 400),
            self.c.dim,
            row.width() - 32.0,
        );
    }

    /// A card with the rows `add` asks for.
    fn card(&self, ui: &mut Ui, add: impl FnOnce(&mut Ui, &mut Rows)) {
        let background = ui.painter().add(Shape::Noop);
        let top = ui.cursor().min;
        let mut rows = Rows {
            count: 0,
            hair: self.c.hair,
        };
        add(ui, &mut rows);
        let r = Rect::from_min_max(
            pos2(top.x + PAD_X, top.y),
            pos2(top.x + PAD_X + CARD_W, ui.cursor().min.y),
        );
        ui.painter().set(
            background,
            Shape::Vec(vec![
                Shape::rect_filled(r, 16.0, self.c.card),
                Shape::rect_stroke(
                    r,
                    16.0,
                    Stroke::new(0.5, self.c.card_edge),
                    StrokeKind::Outside,
                ),
            ]),
        );
    }

    /// The name above a card.
    fn heading(&self, ui: &mut Ui, text: &str) {
        ui.add_space(14.0);
        let (_, r) = ui.allocate_space(vec2(WIN_W, 16.0));
        self.text(
            ui,
            pos2(r.min.x + PAD_X + 16.0, r.center().y),
            text,
            self.font(13.0, 650),
            self.c.fg,
            CARD_W,
        );
        ui.add_space(8.0);
    }

    /// The small dim text under a card.
    fn hint(&self, ui: &mut Ui, text: &str) {
        ui.add_space(8.0);
        let mut job = LayoutJob::default();
        let format = TextFormat {
            line_height: Some(17.0),
            ..TextFormat::simple(self.font(12.0, 400), self.c.dim)
        };
        job.append(text, 0.0, format);
        job.wrap.max_width = CARD_W - 32.0;
        let galley = ui.painter().layout_job(job);
        let (_, r) = ui.allocate_space(vec2(WIN_W, galley.size().y));
        ui.painter()
            .galley(r.min + vec2(PAD_X + 16.0, 0.0), galley, self.c.dim);
    }

    // ------------------------------------------------------------ controls

    /// A pill button in `r`.
    fn button(&self, ui: &mut Ui, id: Id, r: Rect, label: &str, enabled: bool) -> Response {
        let sense = if enabled {
            Sense::click()
        } else {
            Sense::hover()
        };
        let resp = ui.interact(r, id, sense);
        follow_focus(ui, &resp);
        let mut p = ui.painter().clone();
        if !enabled {
            p.multiply_opacity(0.45);
        }
        p.rect_filled(r, 13.0, self.c.button);
        if enabled {
            widgets::feedback(&p, &self.look, r, 13.0, &resp);
            widgets::focus_ring(&p, &self.look, r, 13.0, &resp);
        }
        widgets::text_at(&p, r.center(), label, self.font(13.0, 400), self.c.fg);
        resp
    }

    /// The width of each keycap, and of all of them side by side.
    fn cap_widths(&self, ui: &Ui, caps: &[String]) -> (Vec<f32>, f32) {
        let width = |k: &String| match k.as_str() {
            OR => self.width(ui, k, 400) + 4.0,
            _ => (self.width(ui, k, 510) + 12.0).max(26.0),
        };
        let widths: Vec<f32> = caps.iter().map(width).collect();
        let all = widths.iter().sum::<f32>() + 4.0 * caps.len().saturating_sub(1) as f32;
        (widths, all)
    }

    /// Keycaps side by side, the first at `min`.
    fn caps(&self, p: &Painter, min: Pos2, caps: &[String], widths: &[f32]) {
        let mut x = min.x;
        for (cap, w) in caps.iter().zip(widths) {
            let k = Rect::from_min_size(pos2(x, min.y), vec2(*w, BUTTON_H));
            x += w + 4.0;
            // The word between two shortcuts is no key.
            if cap == OR {
                widgets::text_at(p, k.center(), cap, self.font(13.0, 400), self.c.dim);
                continue;
            }
            p.rect_filled(k.translate(vec2(0.0, 1.5)), 7.0, self.c.key_shadow);
            p.rect_filled(k, 7.0, self.c.key);
            p.rect_stroke(
                k,
                7.0,
                Stroke::new(0.5, self.c.key_ring),
                StrokeKind::Outside,
            );
            widgets::text_at(p, k.center(), cap, self.font(13.0, 510), self.c.fg);
        }
    }

    fn button_width(&self, ui: &Ui, label: &str) -> f32 {
        self.width(ui, label, 400) + 24.0
    }

    /// A pill button that ends at `right`.
    fn button_at(
        &self,
        ui: &mut Ui,
        id: &str,
        right: Pos2,
        label: &str,
        enabled: bool,
    ) -> Response {
        let size = vec2(self.button_width(ui, label), BUTTON_H);
        let r = Rect::from_min_size(pos2(right.x - size.x, right.y - BUTTON_H / 2.0), size);
        self.button(ui, Id::new(("prefs_button", id)), r, label, enabled)
    }

    /// An on/off switch that ends at `right`. True when it was flipped.
    fn switch(&self, ui: &mut Ui, id: &str, right: Pos2, on: &mut bool) -> bool {
        let r = Rect::from_min_size(pos2(right.x - 38.0, right.y - 11.0), vec2(38.0, 22.0));
        let mut child = ui.new_child(
            UiBuilder::new()
                .scope_id(Id::new(("prefs_switch", id)))
                .max_rect(r),
        );
        let resp = widgets::switch(&mut child, &self.look, on);
        follow_focus(ui, &resp);
        resp.changed()
    }

    /// A button that shows `current` and opens a menu of `items` (name, checked), ending at
    /// `right`. Returns the item chosen. Returns the button's left edge too.
    fn popup(
        &self,
        ui: &mut Ui,
        id: &str,
        right: Pos2,
        current: &str,
        items: &[(&str, bool)],
    ) -> (Option<usize>, f32) {
        let id = Id::new(("prefs_popup", id));
        let text = self.line(
            ui.painter(),
            current,
            self.font(13.0, 400),
            self.c.fg,
            POPUP_TEXT_W,
        );
        let w = text.size().x.ceil() + 12.0 + 7.0 + 10.0 + 12.0;
        let r = Rect::from_min_size(
            pos2(right.x - w, right.y - BUTTON_H / 2.0),
            vec2(w, BUTTON_H),
        );
        let resp = ui.interact(r, id, Sense::click());
        follow_focus(ui, &resp);
        let p = ui.painter();
        p.rect_filled(r, 13.0, self.c.button);
        widgets::feedback(p, &self.look, r, 13.0, &resp);
        widgets::focus_ring(p, &self.look, r, 13.0, &resp);
        p.galley(
            pos2(r.min.x + 12.0, r.center().y - text.size().y / 2.0),
            text,
            self.c.fg,
        );
        widgets::paint_icon(p, pos2(r.max.x - 17.0, r.center().y), &UP_DOWN, self.c.fg);
        (self.menu(ui, &resp, items), r.min.x)
    }

    /// The menu of a popup button. Opened with the keyboard, the checked item has the focus;
    /// Tab and the arrows move through the items, Return or Space chooses, Esc closes.
    fn menu(&self, ui: &mut Ui, button: &Response, items: &[(&str, bool)]) -> Option<usize> {
        let ctx = ui.ctx().clone();
        let take_focus = button.id.with("menu_takes_focus");
        let open = Popup::is_id_open(&ctx, Popup::default_response_id(button));
        if button.clicked() && !open && widgets::keyboard(ui) {
            ctx.data_mut(|d| d.insert_temp(take_focus, true));
        }
        let widest = items
            .iter()
            .map(|(name, _)| self.width(ui, name, 400))
            .fold(0.0, f32::max);
        let mut width = (widest + 52.0).max(button.rect.width() - 10.0);
        // Linux: an app's name can be longer than the window is wide. It is cut short then,
        // and shown in full on hover.
        if cfg!(target_os = "linux") {
            width = width.min(WIN_W - 64.0);
        }
        let mut chosen = None;
        Popup::from_toggle_button_response(button)
            .align(RectAlign::BOTTOM_END)
            .gap(6.0)
            .close_behavior(PopupCloseBehavior::CloseOnClick)
            .frame(self.look.popup_frame(12, 5))
            .show(|ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                let rows: Vec<Response> = items
                    .iter()
                    .enumerate()
                    .map(|(i, (name, checked))| {
                        let (r, resp) = ui.allocate_exact_size(vec2(width, 28.0), Sense::click());
                        let on = resp.hovered()
                            || (widgets::keyboard(ui) && ui.memory(|m| m.has_focus(resp.id)));
                        let fg = if on { Color32::WHITE } else { self.c.fg };
                        if on {
                            ui.painter().rect_filled(r, 7.0, widgets::ACCENT);
                        }
                        self.text(
                            ui,
                            pos2(r.min.x + 12.0, r.center().y),
                            name,
                            self.font(13.0, 400),
                            fg,
                            width - 40.0,
                        );
                        let resp = if self.width(ui, name, 400) > width - 40.0 {
                            resp.on_hover_text(*name)
                        } else {
                            resp
                        };
                        if *checked {
                            let at = pos2(r.max.x - 17.0, r.center().y);
                            widgets::paint_icon(ui.painter(), at, &widgets::CHECK, fg);
                        }
                        if resp.clicked() {
                            chosen = Some(i);
                        }
                        resp
                    })
                    .collect();

                let focused = rows.iter().position(|r| ui.memory(|m| m.has_focus(r.id)));
                let (step, escape) = ui.input_mut(|i| {
                    let back = i.consume_key(Modifiers::SHIFT, Key::Tab)
                        | i.consume_key(Modifiers::NONE, Key::ArrowUp);
                    let on = i.consume_key(Modifiers::NONE, Key::Tab)
                        | i.consume_key(Modifiers::NONE, Key::ArrowDown);
                    (
                        i32::from(on) - i32::from(back),
                        i.consume_key(Modifiers::NONE, Key::Escape),
                    )
                });
                let take = ctx
                    .data_mut(|d| d.remove_temp::<bool>(take_focus))
                    .is_some();
                match focused {
                    Some(at) => {
                        let filter = EventFilter {
                            tab: true,
                            horizontal_arrows: true,
                            vertical_arrows: true,
                            escape: true,
                        };
                        ui.memory_mut(|m| m.set_focus_lock_filter(rows[at].id, filter));
                        if step != 0 {
                            let next = (at as i32 + step).rem_euclid(rows.len() as i32) as usize;
                            rows[next].request_focus();
                        }
                    }
                    None if take || step != 0 => {
                        let at = items.iter().position(|(_, checked)| *checked).unwrap_or(0);
                        if let Some(row) = rows.get(at) {
                            row.request_focus();
                        }
                    }
                    None => {}
                }
                if escape || chosen.is_some() {
                    ui.close();
                    if widgets::keyboard(ui) {
                        button.request_focus();
                    }
                }
            });
        chosen
    }

    /// A popup button to choose one of `options` (value, name) for `value`.
    fn choose<T: Copy + PartialEq>(
        &self,
        ui: &mut Ui,
        id: &str,
        right: Pos2,
        value: &mut T,
        options: &[(T, &str)],
    ) -> (bool, f32) {
        let current = options
            .iter()
            .find(|(v, _)| v == value)
            .map_or("", |(_, name)| name);
        let items: Vec<(&str, bool)> = options
            .iter()
            .map(|(v, name)| (*name, v == value))
            .collect();
        let (chosen, left) = self.popup(ui, id, right, current, &items);
        match chosen {
            Some(i) if options[i].0 != *value => {
                *value = options[i].0;
                (true, left)
            }
            _ => (false, left),
        }
    }

    /// A slider with its value written behind it, the two ending at `right`. The arrow keys
    /// move it by one. `widest` is the longest text the value can become: the track does not
    /// move while the value changes. True when the value changed.
    fn slider(
        &self,
        ui: &mut Ui,
        id: &str,
        right: Pos2,
        value: &mut u32,
        range: (u32, u32),
        texts: Texts,
    ) -> bool {
        let id = Id::new(("prefs_slider", id));
        let (min, max) = range;
        let (unit, widest) = texts;
        let text_w = self.width(ui, widest, 400).max(34.0);
        let right_of_track = right.x - text_w - 12.0;
        let r = Rect::from_min_size(
            pos2(right_of_track - SLIDER_W, right.y - 10.0),
            vec2(SLIDER_W, 20.0),
        );
        let resp = ui.interact(r.expand2(vec2(11.0, 0.0)), id, Sense::click_and_drag());
        follow_focus(ui, &resp);
        let before = *value;
        if resp.is_pointer_button_down_on()
            && let Some(at) = resp.interact_pointer_pos()
        {
            let t = ((at.x - r.min.x) / r.width()).clamp(0.0, 1.0);
            *value = min + (t * (max - min) as f32).round() as u32;
        }
        if ui.memory(|m| m.has_focus(id)) {
            let filter = EventFilter {
                horizontal_arrows: true,
                vertical_arrows: true,
                ..Default::default()
            };
            ui.memory_mut(|m| m.set_focus_lock_filter(id, filter));
            let step = ui.input_mut(|i| {
                let down = i.count_and_consume_key(Modifiers::NONE, Key::ArrowLeft)
                    + i.count_and_consume_key(Modifiers::NONE, Key::ArrowDown);
                let up = i.count_and_consume_key(Modifiers::NONE, Key::ArrowRight)
                    + i.count_and_consume_key(Modifiers::NONE, Key::ArrowUp);
                up as i64 - down as i64
            });
            if step != 0 {
                *value = (i64::from(*value) + step).clamp(i64::from(min), i64::from(max)) as u32;
            }
        }
        let changed = *value != before;
        if changed {
            ui.ctx().request_repaint();
        }

        let t = (value.saturating_sub(min)) as f32 / (max - min).max(1) as f32;
        let x = r.min.x + t.clamp(0.0, 1.0) * r.width();
        // At the ends the knob stays clear of the value.
        let knob_x = x.clamp(r.min.x + 9.0, r.max.x - 9.0);
        let p = ui.painter();
        let track = Rect::from_min_size(pos2(r.min.x, r.min.y + 8.0), vec2(r.width(), 4.0));
        p.rect_filled(track, 2.0, self.c.track);
        p.rect_filled(track.with_max_x(x.max(track.min.x)), 2.0, widgets::ACCENT);
        let knob = Rect::from_center_size(pos2(knob_x, r.center().y), vec2(22.0, 16.0));
        let shadow = Shadow {
            offset: [0, 1],
            blur: 4,
            spread: 0,
            color: black(0.22),
        };
        p.add(shadow.as_shape(knob, 8.0));
        p.rect_filled(knob, 8.0, Color32::WHITE);
        widgets::feedback(p, &self.look, knob, 8.0, &resp);
        p.rect_stroke(knob, 8.0, Stroke::new(0.5, black(0.2)), StrokeKind::Outside);
        widgets::focus_ring(p, &self.look, knob, 8.0, &resp);
        let shown = format!("{value}{unit}");
        p.text(
            right,
            Align2::RIGHT_CENTER,
            shown,
            self.font(13.0, 400),
            self.c.fg,
        );
        changed
    }

    /// The row of a save folder: its path and "Choose…". True when the button was clicked.
    fn folder_row(&self, ui: &mut Ui, row: Rect, id: &str, dir: &std::path::Path) -> bool {
        let label = self.label(ui, row, "Save folder");
        let right = pos2(row.max.x - 12.0, row.center().y);
        let button = self.button_at(ui, id, right, "Choose…", true);
        let path_right = button.rect.min.x - 18.0;
        let max_w = path_right - label.max.x - 16.0 - 25.0;
        let galley = self.line(
            ui.painter(),
            &short_path(dir),
            self.font(13.0, 400),
            self.c.fg,
            max_w,
        );
        let at = pos2(
            path_right - galley.size().x,
            right.y - galley.size().y / 2.0,
        );
        let path = Rect::from_min_size(at, galley.size());
        ui.painter().galley(at, galley, self.c.fg);
        widgets::paint_icon(
            ui.painter(),
            pos2(at.x - 16.0, right.y),
            &FOLDER,
            FOLDER_BLUE,
        );
        ui.interact(path, Id::new(("prefs_path", id)), Sense::hover())
            .on_hover_text(dir.display().to_string());
        button.clicked()
    }

    /// A borderless × of an extra folder or a shortcut, painted only while `shown`.
    fn cross(&self, ui: &mut Ui, id: Id, center: Pos2, shown: bool, tip: &str) -> Response {
        let r = Rect::from_center_size(center, vec2(20.0, 20.0));
        let resp = ui.interact(r, id, Sense::click());
        follow_focus(ui, &resp);
        if shown {
            let p = ui.painter();
            widgets::feedback(p, &self.look, r, 10.0, &resp);
            widgets::focus_ring(p, &self.look, r, 10.0, &resp);
            widgets::paint_icon(p, center, &CROSS, self.c.dim);
        }
        resp.on_hover_text(tip)
    }
}

/// A slider's unit, and the longest text its value can become.
type Texts = (&'static str, &'static str);

const FOLDER_BLUE: Color32 = Color32::from_rgb(0x5b, 0x9b, 0xee);

/// The name of a shortcut's row.
fn row_name(id: &str, fallback: &str, delay_secs: u32) -> String {
    match id {
        "area" => "Capture area",
        "previous" => "Capture previous area",
        "full" => "Capture full screen",
        "timed" => return format!("Timed capture ({delay_secs} s)"),
        "window" => "Capture window",
        "latest" => "Open latest image",
        "clipboard" => "Open from clipboard",
        "record" => "Record video",
        "rec_pause" => "Pause or resume",
        "rec_stop" => "Stop recording",
        // "To <folder>" of an extra folder.
        _ => fallback,
    }
    .to_string()
}

/// The keycaps of a shortcut, in the order the system writes them: symbols on macOS, names
/// on Linux.
fn keycaps(k: &Hotkey) -> Vec<String> {
    let linux = cfg!(target_os = "linux");
    let modifiers = if linux {
        [
            (k.super_key, "Super"),
            (k.cmd || k.ctrl, "Ctrl"),
            (k.alt, "Alt"),
            (k.shift, "Shift"),
        ]
    } else {
        [(k.ctrl, "⌃"), (k.alt, "⌥"), (k.shift, "⇧"), (k.cmd, "⌘")]
    };
    let mut caps: Vec<String> = modifiers
        .into_iter()
        .filter(|(on, _)| *on)
        .map(|(_, cap)| cap.to_string())
        .collect();
    caps.push(if linux {
        linux_key(&k.code)
    } else {
        key_symbol(&k.code)
    });
    caps
}

/// A key as a Linux keyboard names it, where `key_symbol` has a macOS symbol.
fn linux_key(code: &str) -> String {
    match code {
        "Enter" | "Tab" | "Backspace" | "Delete" => code.to_string(),
        "Escape" => "Esc".to_string(),
        _ => key_symbol(code),
    }
}

/// What stands between the keycaps of two shortcuts for one action, as GNOME words it.
const OR: &str = "or";

/// The keycaps of a shortcut as the desktop words it ("Super+Shift+C"), or of two ("Super+C
/// or Print", on KDE "Super+C, Print") with `OR` between them. Anything else it may say stays
/// in one piece.
fn worded_caps(text: &str) -> Vec<String> {
    let mut caps: Vec<String> = Vec::new();
    for combo in text.split(" or ").flat_map(|s| s.split(", ")) {
        // "Ctrl++": the second plus is the key.
        let (head, plus) = match combo.strip_suffix("++") {
            Some(head) => (head, Some("+")),
            None => (combo, None),
        };
        let parts: Vec<&str> = head.split('+').chain(plus).collect();
        if parts.iter().any(|p| p.is_empty()) {
            return vec![text.to_string()];
        }
        if !caps.is_empty() {
            caps.push(OR.to_string());
        }
        caps.extend(parts.into_iter().map(str::to_string));
    }
    caps
}

/// When the body last scrolled, for the scroll bar that shows only then.
#[derive(Clone, Copy, Default)]
struct Scrolled {
    offset: Option<f32>,
    at: Option<f64>,
}

/// How visible the scroll bar is: fully for a moment after scrolling, then it fades out.
fn scroll_bar_opacity(ctx: &egui::Context, at: Option<f64>) -> f32 {
    const STAYS: f64 = 1.0;
    const FADES: f64 = 0.25;
    let Some(since) = at.map(|at| ctx.input(|i| i.time) - at) else {
        return 0.0;
    };
    if since < STAYS {
        ctx.request_repaint_after(std::time::Duration::from_secs_f64(STAYS - since));
        1.0
    } else if since < STAYS + FADES {
        ctx.request_repaint();
        (1.0 - (since - STAYS) / FADES) as f32
    } else {
        0.0
    }
}

/// The overlay scroll bar of macOS: thin, over the content and hidden at rest.
fn scroll_style(opacity: f32) -> egui::style::ScrollStyle {
    let mut style = egui::style::ScrollStyle::floating();
    style.bar_width = 8.0;
    style.floating_width = 6.0;
    style.floating_allocated_width = 0.0;
    style.bar_inner_margin = 0.0;
    style.bar_outer_margin = 3.0;
    style.handle_min_length = 30.0;
    style.foreground_color = true;
    style.dormant_background_opacity = 0.0;
    style.active_background_opacity = 0.0;
    style.interact_background_opacity = 0.0;
    style.dormant_handle_opacity = 0.42 * opacity;
    style.active_handle_opacity = 0.42 * opacity;
    style.interact_handle_opacity = 0.55 * opacity;
    // No fading of rows at the edges.
    style.fade.strength = 0.0;
    style
}

impl Prefs {
    /// Draws the settings into `ui`, the contents of their window. Returns true when the
    /// window should close.
    pub fn draw(&mut self, ui: &mut Ui, s: &mut Settings, out: &mut PrefsOut) -> bool {
        // First of all: while a shortcut is recorded, the keys belong to it alone. They
        // close nothing, press no button and move no focus.
        if self.capturing.is_some() {
            self.record_key(ui, s, out);
            ui.input_mut(|i| {
                i.events
                    .retain(|e| !matches!(e, Event::Key { .. } | Event::Text(_)))
            });
        }
        let ctx = ui.ctx().clone();
        let close = self.begin_frame(&ctx);
        let full = ui.max_rect();
        let h = Self::height(ctx.input(|i| i.viewport().monitor_size));
        self.measure_embedding(&ctx, h, full.height());
        #[cfg(target_os = "macos")]
        if !ctx.embed_viewports() {
            crate::platform::dress_settings_window(&self.title());
        }
        let look = widgets::begin_style(ui, widgets::system_dark(&ctx));
        // Linux: tooltips wrap inside the window (a folder's path can be long).
        #[cfg(target_os = "linux")]
        ctx.all_styles_mut(|style| style.spacing.tooltip_width = WIN_W - 48.0);
        let family = widgets::family(400);
        let page = Page {
            look,
            c: Colors::new(look.dark),
            system_font: ctx.fonts(|f| f.definitions().families.contains_key(&family)),
        };
        ui.painter().rect_filled(full, 0.0, page.c.window);
        ui.spacing_mut().item_spacing = Vec2::ZERO;
        self.header(ui, &page, full, out);
        self.body(ui, &page, full, s, out);
        widgets::end_style(&ctx);
        close
    }

    /// The tab's name and the tabs. What is left of it moves the window.
    fn header(&mut self, ui: &mut Ui, page: &Page, full: Rect, out: &mut PrefsOut) {
        let c = page.c;
        widgets::drag_area(
            ui,
            Rect::from_min_size(full.min, vec2(full.width(), HEADER_H)),
        );
        let middle = full.center().x;
        if cfg!(target_os = "macos") {
            let title = pos2(middle, full.min.y + TITLE_H / 2.0);
            widgets::text_at(
                ui.painter(),
                title,
                self.tab.name(),
                page.font(13.5, 650),
                c.fg,
            );
        }

        let width = TABS.len() as f32 * TAB_W + 8.0;
        let bar = Rect::from_min_size(
            pos2(middle - width / 2.0, full.min.y + TITLE_H),
            vec2(width, TABS_H),
        );
        let p = ui.painter();
        let dark = page.look.dark;
        let shadow = Shadow {
            offset: [0, 1],
            blur: 4,
            spread: 0,
            color: page.look.drop,
        };
        p.add(shadow.as_shape(bar, 21.0));
        p.rect_filled(bar, 21.0, c.bar);
        if dark {
            p.rect_stroke(bar, 21.0, Stroke::new(0.5, white(0.14)), StrokeKind::Inside);
            let top = bar.with_max_y(bar.min.y + 10.0);
            p.with_clip_rect(top).rect_stroke(
                bar,
                21.0,
                Stroke::new(0.5, white(0.22)),
                StrokeKind::Inside,
            );
        } else {
            p.rect_stroke(bar, 21.0, Stroke::new(0.5, black(0.1)), StrokeKind::Outside);
            p.rect_stroke(
                bar,
                21.0,
                Stroke::new(0.5, Color32::WHITE),
                StrokeKind::Inside,
            );
        }

        for (i, tab) in TABS.into_iter().enumerate() {
            let min = bar.min + vec2(4.0 + i as f32 * TAB_W, 4.0);
            let r = Rect::from_min_size(min, vec2(TAB_W, 54.0));
            let resp = ui.interact(r, Id::new(("prefs_tab", i)), Sense::click_and_drag());
            let chosen = tab == self.tab;
            let p = ui.painter();
            if chosen {
                p.rect_filled(r, 17.0, c.sel_bg);
            }
            widgets::feedback(p, &page.look, r, 17.0, &resp);
            widgets::focus_ring(p, &page.look, r, 17.0, &resp);
            let color = if chosen { c.sel } else { c.sub };
            let icon = match tab {
                Tab::General => &GEAR,
                Tab::Screenshots => &CAMERA,
                Tab::Video => &MOVIE,
                Tab::About => &INFO,
            };
            widgets::paint_icon(p, pos2(r.center().x, r.min.y + 18.5), icon, color);
            widgets::text_at(
                p,
                pos2(r.center().x, r.min.y + 40.0),
                tab.name(),
                page.font(12.0, 510),
                color,
            );
            if resp.clicked() && !chosen {
                self.tab = tab;
                self.cancel_capture(out);
                ui.ctx().request_repaint();
            }
        }
    }

    /// The scrolling part under the header.
    fn body(&mut self, ui: &mut Ui, page: &Page, full: Rect, s: &mut Settings, out: &mut PrefsOut) {
        let ctx = ui.ctx().clone();
        let rect = Rect::from_min_max(pos2(full.min.x, full.min.y + HEADER_H), full.max);
        let memory = Id::new(("prefs_scrolled", self.tab.name()));
        let mut scrolled: Scrolled = ctx.data(|d| d.get_temp(memory)).unwrap_or_default();
        let opacity = scroll_bar_opacity(&ctx, scrolled.at);
        let mut child = ui.new_child(UiBuilder::new().id_salt("prefs_body").max_rect(rect));
        child.spacing_mut().scroll = scroll_style(opacity);
        let mut area = egui::ScrollArea::vertical()
            .id_salt(("prefs_body", self.tab.name()))
            .max_height(rect.height())
            .auto_shrink([false, false])
            .scroll_bar_rect(rect.with_max_y(rect.max.y - BAR_END));
        // As under a macOS menu, nothing scrolls while a popup is open: it would follow
        // its button over the title and the tabs.
        if Popup::is_any_open(&ctx) {
            area = area.scroll_source(ScrollSource::NONE);
        }
        // Check pictures: LS_PREFS_SCROLL=<points> scrolls the body down.
        if let (true, Some(off)) = (
            cfg!(debug_assertions),
            std::env::var("LS_PREFS_SCROLL").ok(),
        ) {
            area = area.vertical_scroll_offset(off.parse().unwrap_or(0.0));
        }
        let shown = area.show(&mut child, |ui| {
            ui.set_width(WIN_W);
            ui.add_space(1.0);
            match self.tab {
                Tab::General => self.general_page(ui, page, s, out),
                Tab::Screenshots => self.screenshots_page(ui, page, s, out),
                Tab::Video => self.video_page(ui, page, s, out),
                Tab::About => about_page(ui, page),
            }
            // Just small enough for General to fit without scrolling.
            ui.add_space(18.0);
        });
        let offset = shown.state.offset().y;
        if scrolled
            .offset
            .is_some_and(|before| (before - offset).abs() > 0.5)
        {
            scrolled.at = Some(ctx.input(|i| i.time));
            ctx.request_repaint();
        }
        scrolled.offset = Some(offset);
        ctx.data_mut(|d| d.insert_temp(memory, scrolled));
        #[cfg(test)]
        {
            self.body_h = shown.content_size.y;
        }
    }

    // ------------------------------------------------------------ General

    fn general_page(&mut self, ui: &mut Ui, page: &Page, s: &mut Settings, out: &mut PrefsOut) {
        let right = |r: Rect| pos2(r.max.x - 12.0, r.center().y);
        page.card(ui, |ui, rows| {
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Launch at login");
            let mut on = crate::platform::login_item_enabled();
            if page.switch(ui, "login", right(r), &mut on) {
                crate::platform::set_login_item(on);
            }
            // The same setting as the box on the start window (see home_view.rs).
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Show start window at launch");
            out.changed |= page.switch(ui, "start_window", right(r), &mut s.show_start_window);
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Sound effects");
            out.changed |= page.switch(ui, "sound", right(r), &mut s.sound);
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Appearance");
            let options =
                [Appearance::System, Appearance::Light, Appearance::Dark].map(|a| (a, a.label()));
            out.changed |= page
                .choose(ui, "appearance", right(r), &mut s.appearance, &options)
                .0;
        });

        page.heading(ui, "File names");
        page.card(ui, |ui, rows| {
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Filename template");
            out.changed |= text_field(ui, page, right(r), &mut s.name_template);
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Apply to reopened files");
            out.changed |= page.switch(ui, "reopened", right(r), &mut s.apply_template_reopened);
        });
        page.hint(
            ui,
            "%Y 4-digit year, %y 2-digit year, %m month, %d day, %H hour, %M minutes, %S seconds, %R 5 random symbols, %T file type",
        );

        #[cfg(target_os = "macos")]
        {
            page.heading(ui, "Permissions");
            self.permission_card(ui, page);
        }

        ui.add_space(12.0);
        page.card(ui, |ui, rows| {
            let r = rows.next(ui, TALL_ROW_H);
            page.label_with_note(
                ui,
                r,
                "Reset all settings",
                "ALL settings in the application will be reset",
            );
            if page
                .button_at(ui, "reset", right(r), "Reset", true)
                .clicked()
            {
                *s = Settings::default();
                out.changed = true;
                out.hotkeys_changed = true;
                out.save_dir_changed = true;
            }
        });
    }

    /// What DyoSnap may do, read from the system. The status is read again when the window
    /// gets the focus back (the person comes from System Settings), not every frame.
    #[cfg(target_os = "macos")]
    fn permission_card(&mut self, ui: &mut Ui, page: &Page) {
        use crate::platform::{MicStatus, Pane};
        let (screen, mic) = *self.perms.get_or_insert_with(|| {
            (
                crate::platform::screen_recording_allowed(),
                crate::platform::mic_status(),
            )
        });
        let status = [
            (
                "Screen Recording",
                Pane::ScreenRecording,
                screen,
                if screen { "Allowed" } else { "Not allowed" },
            ),
            (
                "Microphone",
                Pane::Microphone,
                mic == MicStatus::Allowed,
                match mic {
                    MicStatus::Allowed => "Allowed",
                    MicStatus::Denied => "Not allowed",
                    MicStatus::NotAsked => "Not asked yet",
                },
            ),
        ];
        page.card(ui, |ui, rows| {
            for (label, pane, allowed, text) in status {
                let r = rows.next(ui, ROW_H);
                page.label(ui, r, label);
                let right = pos2(r.max.x - 12.0, r.center().y);
                let font = page.font(13.0, 510);
                if allowed {
                    // Without a button the text ends a little further in, as in the design.
                    let p = ui.painter();
                    let at = p.text(right, Align2::RIGHT_CENTER, text, font, page.c.ok);
                    widgets::paint_icon(
                        p,
                        pos2(at.min.x - 12.0, right.y),
                        &widgets::CHECK.sized(12.0),
                        page.c.ok,
                    );
                } else {
                    let button = page.button_at(ui, label, right, "Open System Settings", true);
                    if button.clicked() {
                        crate::platform::open_privacy(pane);
                    }
                    let end = pos2(button.rect.min.x - 12.0, right.y);
                    ui.painter()
                        .text(end, Align2::RIGHT_CENTER, text, font, page.c.warn);
                }
            }
        });
    }

    // ------------------------------------------------------------ Screenshots

    fn screenshots_page(&mut self, ui: &mut Ui, page: &Page, s: &mut Settings, out: &mut PrefsOut) {
        let right = |r: Rect| pos2(r.max.x - 12.0, r.center().y);
        page.card(ui, |ui, rows| {
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "After screenshot");
            let options = [
                AfterCapture::OpenEditor,
                AfterCapture::SaveAndCopy,
                AfterCapture::CopyOnly,
            ]
            .map(|a| (a, a.label()));
            out.changed |= page
                .choose(ui, "after", right(r), &mut s.after_capture, &options)
                .0;
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Timed capture after");
            out.changed |= page.slider(
                ui,
                "delay",
                right(r),
                &mut s.delay_secs,
                (1, 30),
                (" s", "30 s"),
            );
        });

        page.heading(ui, "Files");
        page.card(ui, |ui, rows| {
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Image file format");
            let options = [(ImageFormat::Png, "PNG"), (ImageFormat::Jpg, "JPEG")];
            out.changed |= page
                .choose(ui, "format", right(r), &mut s.format, &options)
                .0;
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "JPEG quality");
            let mut quality = u32::from(s.jpeg_quality);
            if page.slider(ui, "jpeg", right(r), &mut quality, (10, 100), ("%", "100%")) {
                s.jpeg_quality = quality as u8;
                out.changed = true;
            }
            let r = rows.next(ui, ROW_H);
            if page.folder_row(ui, r, "save_folder", &s.save_dir) {
                out.pick_save_dir = true;
            }
            self.extra_dir_rows(ui, rows, page, s, out);
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Autosave screenshots");
            out.changed |= page.switch(ui, "autosave", right(r), &mut s.autosave);
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Shrink Retina snaps");
            out.changed |= page.switch(ui, "shrink", right(r), &mut s.shrink_retina);
        });

        page.heading(ui, "Clipboard and editor");
        page.card(ui, |ui, rows| {
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Copy the image");
            // Linux copies PNG only: TIFF is a macOS clipboard format.
            if !cfg!(target_os = "linux") {
                let options = [(ClipFormat::Png, "PNG"), (ClipFormat::Tiff, "TIFF")];
                // The popup is left of the switch, and comes first for Tab too.
                let end = pos2(right(r).x - 38.0 - 12.0, right(r).y);
                out.changed |= page
                    .choose(ui, "clip_format", end, &mut s.clip_format, &options)
                    .0;
            }
            out.changed |= page.switch(ui, "copy_image", right(r), &mut s.copy_image);
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Copy the path");
            out.changed |= page.switch(ui, "copy_path", right(r), &mut s.copy_path);
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "External image editor");
            external_editor(ui, page, right(r), s, out);
        });

        page.heading(ui, "Shortcuts");
        let actions = screenshot_actions(s);
        self.shortcut_card(ui, page, s, &actions, out);
    }

    /// The extra save folders, and the row that adds one.
    fn extra_dir_rows(
        &mut self,
        ui: &mut Ui,
        rows: &mut Rows,
        page: &Page,
        s: &mut Settings,
        out: &mut PrefsOut,
    ) {
        let mut remove = None;
        for dir in s.extra_dirs.iter() {
            let r = rows.next(ui, ROW_H);
            let x = r.min.x + 16.0;
            widgets::paint_icon(
                ui.painter(),
                pos2(x + 9.0, r.center().y),
                &FOLDER,
                FOLDER_BLUE,
            );
            let max_w = r.width() - 16.0 - 25.0 - 44.0;
            let font = page.font(13.0, 400);
            let path = page.text(
                ui,
                pos2(x + 25.0, r.center().y),
                &short_path(&dir.path),
                font,
                page.c.fg,
                max_w,
            );
            ui.interact(path, Id::new(("prefs_extra_path", dir.id)), Sense::hover())
                .on_hover_text(dir.path.display().to_string());
            let id = Id::new(("prefs_extra_remove", dir.id));
            let at = pos2(r.max.x - 22.0, r.center().y);
            if page.cross(ui, id, at, true, "Remove this folder").clicked() {
                remove = Some(dir.id);
            }
        }
        if let Some(id) = remove {
            if self.capturing.as_deref() == Some(folder_action(id).as_str()) {
                self.cancel_capture(out);
            }
            s.remove_extra_dir(id);
            out.changed = true;
            out.hotkeys_changed = true;
            ui.ctx().request_repaint();
        }
        let r = rows.next(ui, TALL_ROW_H);
        page.label_with_note(ui, r, "More folders", "Optional, up to 9");
        let right = pos2(r.max.x - 12.0, r.center().y);
        let room = s.extra_dirs.len() < MAX_EXTRA_DIRS;
        if page
            .button_at(ui, "add_folder", right, "Add folder", room)
            .clicked()
        {
            out.pick_extra_dir = true;
        }
    }

    // ------------------------------------------------------------ Video

    fn video_page(&mut self, ui: &mut Ui, page: &Page, s: &mut Settings, out: &mut PrefsOut) {
        let right = |r: Rect| pos2(r.max.x - 12.0, r.center().y);
        page.card(ui, |ui, rows| {
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Recording frame rate");
            let names = [10, 15, 24, 30, 60].map(|f| (f, format!("{f} fps")));
            let items: Vec<(&str, bool)> = names
                .iter()
                .map(|(f, name)| (name.as_str(), *f == s.fps))
                .collect();
            if let Some(i) = page
                .popup(ui, "fps", right(r), &format!("{} fps", s.fps), &items)
                .0
                && names[i].0 != s.fps
            {
                s.fps = names[i].0;
                out.changed = true;
            }
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Recording quality");
            let options =
                [Quality::High, Quality::Medium, Quality::Low].map(|q| (q, q.short_label()));
            out.changed |= page
                .choose(ui, "quality", right(r), &mut s.quality, &options)
                .0;
            #[cfg(target_os = "linux")]
            if let Some(note) = crate::platform::encoder_note() {
                let r = rows.next(ui, NOTE_ROW_H);
                let at = pos2(r.min.x + 16.0, r.center().y);
                page.text(
                    ui,
                    at,
                    note,
                    page.font(12.0, 400),
                    page.c.dim,
                    r.width() - 32.0,
                );
            }
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Save as");
            let options =
                [VideoFormat::Mp4, VideoFormat::Mov, VideoFormat::Gif].map(|f| (f, f.label()));
            if page
                .choose(ui, "video_format", right(r), &mut s.video_format, &options)
                .0
            {
                out.changed = true;
                ui.ctx().request_repaint();
            }
            if s.video_format == VideoFormat::Gif {
                gif_rows(ui, rows, page, s, out);
            }
        });

        page.heading(ui, "Files");
        page.card(ui, |ui, rows| {
            let r = rows.next(ui, ROW_H);
            if page.folder_row(ui, r, "video_folder", &s.video_dir) {
                out.pick_video_dir = true;
            }
            let r = rows.next(ui, ROW_H);
            page.label(ui, r, "Autosave movies");
            out.changed |= page.switch(ui, "autosave_movies", right(r), &mut s.autosave_movies);
        });

        page.heading(ui, "Shortcuts");
        self.shortcut_card(ui, page, s, &video_actions(), out);
    }

    // ------------------------------------------------------------ Shortcuts

    fn shortcut_card(
        &mut self,
        ui: &mut Ui,
        page: &Page,
        s: &mut Settings,
        actions: &[(String, String)],
        out: &mut PrefsOut,
    ) {
        // Linux: the desktop owns global shortcuts. Show what it has; changes happen there.
        if let Some(live) = s.live_keys.clone() {
            self.cancel_capture(out);
            page.card(ui, |ui, rows| {
                for (id, fallback) in actions {
                    let r = rows.next(ui, ROW_H);
                    let keys = live.get(id).map(String::as_str).filter(|k| !k.is_empty());
                    desktop_row(
                        ui,
                        page,
                        r,
                        s,
                        id,
                        &row_name(id, fallback, s.delay_secs),
                        keys,
                    );
                }
            });
            page.hint(
                ui,
                "Your desktop manages global shortcuts. Change them in GNOME Settings › Apps › DyoSnap or KDE System Settings › Shortcuts.",
            );
            if self.can_configure_keys {
                ui.add_space(10.0);
                let (_, r) = ui.allocate_space(vec2(WIN_W, BUTTON_H));
                let right = pos2(r.max.x - PAD_X, r.center().y);
                if page
                    .button_at(ui, "configure_keys", right, "Change Shortcuts…", true)
                    .clicked()
                {
                    out.configure_keys = true;
                }
            }
            return;
        }
        page.card(ui, |ui, rows| {
            for (id, fallback) in actions {
                let r = rows.next(ui, ROW_H);
                self.shortcut_row(
                    ui,
                    page,
                    r,
                    s,
                    id,
                    &row_name(id, fallback, s.delay_secs),
                    out,
                );
            }
        });
        page.hint(
            ui,
            "Click a shortcut, then press the new keys. Esc cancels.",
        );
    }

    /// One action and its keys. A click on the keys records new ones; the × that shows under
    /// the pointer or the keyboard clears them.
    #[allow(clippy::too_many_arguments)]
    fn shortcut_row(
        &mut self,
        ui: &mut Ui,
        page: &Page,
        row: Rect,
        s: &mut Settings,
        id: &str,
        label: &str,
        out: &mut PrefsOut,
    ) {
        let c = page.c;
        let capturing = self.capturing.as_deref() == Some(id);
        let key = s.hotkey(id);
        let caps = key
            .as_ref()
            .filter(|_| !capturing)
            .map(keycaps)
            .unwrap_or_default();
        let (cap_widths, caps_w) = page.cap_widths(ui, &caps);
        let word = if capturing {
            "Press keys…"
        } else {
            "Not set"
        };
        let width = if caps.is_empty() {
            page.width(ui, word, 400) + 20.0
        } else {
            caps_w
        };
        let right = pos2(row.max.x - 12.0, row.center().y);
        let r = Rect::from_min_size(
            pos2(right.x - width, right.y - BUTTON_H / 2.0),
            vec2(width, BUTTON_H),
        );
        let key_id = Id::new(("prefs_key", id));
        let clear_id = Id::new(("prefs_clear", id));
        let clear_at = pos2(r.min.x - 16.0, right.y);

        let max_w = clear_at.x - 12.0 - row.min.x - 16.0;
        let at = page.text(
            ui,
            pos2(row.min.x + 16.0, right.y),
            label,
            page.font(13.0, 400),
            c.fg,
            max_w,
        );
        label_hover(ui, page, at, s, id, label, max_w);

        // Nothing to clear without keys, unless new ones are being recorded.
        let mut refocus = false;
        if key.is_some() || capturing {
            let shown = capturing
                || ui.rect_contains_pointer(row)
                || (widgets::keyboard(ui)
                    && ui.memory(|m| m.has_focus(clear_id) || m.has_focus(key_id)));
            if page
                .cross(ui, clear_id, clear_at, shown, "Clear this shortcut")
                .clicked()
            {
                s.keys.insert(id.to_string(), None);
                out.changed = true;
                out.hotkeys_changed = true;
                if capturing {
                    self.cancel_capture(out);
                }
                refocus = widgets::keyboard(ui);
                ui.ctx().request_repaint();
            }
        }

        let resp = ui.interact(r, key_id, Sense::click());
        follow_focus(ui, &resp);
        let p = ui.painter();
        if capturing {
            p.rect_filled(r, 8.0, widgets::ACCENT);
            widgets::text_at(p, r.center(), word, page.font(13.0, 400), Color32::WHITE);
        } else {
            widgets::feedback(p, &page.look, r, 8.0, &resp);
            if caps.is_empty() {
                widgets::text_at(p, r.center(), word, page.font(13.0, 400), c.dim);
            }
            page.caps(p, r.min, &caps, &cap_widths);
        }
        widgets::focus_ring(p, &page.look, r, 8.0, &resp);
        let resp = resp.on_hover_text("Click, then press the new shortcut");

        if resp.clicked() {
            if capturing {
                self.cancel_capture(out);
            } else {
                if self.capturing.is_none() {
                    out.capture_started = true;
                }
                self.capturing = Some(id.to_string());
                resp.request_focus();
            }
            ui.ctx().request_repaint();
        }

        // The × is gone now: the keycap takes over its focus. Only after it was added, or
        // the same Enter would press it too and start recording.
        if refocus {
            ui.memory_mut(|m| m.request_focus(key_id));
        }

        // While it records, the keycap keeps the focus, and Tab and the arrows with it.
        let records = self.capturing.as_deref() == Some(id);
        ui.memory_mut(|m| {
            if records && m.focused().is_none() {
                m.request_focus(key_id);
            }
            if m.has_focus(key_id) {
                let filter = if records {
                    EventFilter {
                        tab: true,
                        horizontal_arrows: true,
                        vertical_arrows: true,
                        escape: true,
                    }
                } else {
                    EventFilter::default()
                };
                m.set_focus_lock_filter(key_id, filter);
            }
        });
    }
}

/// The hover text of a shortcut's name: the folder's path, else the whole name where long
/// keys (Linux) cut it short.
fn label_hover(ui: &Ui, page: &Page, at: Rect, s: &Settings, id: &str, label: &str, max_w: f32) {
    let cut = || (page.width(ui, label, 400) > max_w).then(|| label.to_string());
    if let Some(text) = folder_path(s, id).or_else(cut) {
        ui.interact(at, Id::new(("prefs_key_label", id)), Sense::hover())
            .on_hover_text(text);
    }
}

/// Linux: one action and the keys the desktop has for it, which are changed there.
fn desktop_row(
    ui: &mut Ui,
    page: &Page,
    row: Rect,
    s: &Settings,
    id: &str,
    label: &str,
    keys: Option<&str>,
) {
    let c = page.c;
    let right = pos2(row.max.x - 12.0, row.center().y);
    // What the name keeps at least.
    let room = row.width() - 28.0 - 110.0;
    let caps = keys.map(worded_caps).unwrap_or_default();
    let (widths, caps_w) = page.cap_widths(ui, &caps);
    let text = keys.unwrap_or("Not set");
    // Words the caps have no room for go into one, cut short.
    let cut = caps_w > room;
    let width = if cut {
        room
    } else if caps.is_empty() {
        page.width(ui, text, 400) + 20.0
    } else {
        caps_w
    };
    let r = Rect::from_min_size(
        pos2(right.x - width, right.y - BUTTON_H / 2.0),
        vec2(width, BUTTON_H),
    );
    if cut {
        ui.painter().rect_filled(r, 7.0, c.key);
        ui.painter()
            .rect_stroke(r, 7.0, Stroke::new(0.5, c.key_ring), StrokeKind::Outside);
        page.text(
            ui,
            pos2(r.min.x + 8.0, right.y),
            text,
            page.font(13.0, 510),
            c.fg,
            width - 16.0,
        );
        ui.interact(r, Id::new(("prefs_desktop_keys", id)), Sense::hover())
            .on_hover_text(text);
    } else if caps.is_empty() {
        widgets::text_at(ui.painter(), r.center(), text, page.font(13.0, 400), c.dim);
    } else {
        page.caps(ui.painter(), r.min, &caps, &widths);
    }
    let max_w = r.min.x - 12.0 - row.min.x - 16.0;
    let at = page.text(
        ui,
        pos2(row.min.x + 16.0, right.y),
        label,
        page.font(13.0, 400),
        c.fg,
        max_w,
    );
    label_hover(ui, page, at, s, id, label, max_w);
}

/// The filename template's field, ending at `right`. True when the text changed.
fn text_field(ui: &mut Ui, page: &Page, right: Pos2, text: &mut String) -> bool {
    let r = Rect::from_min_size(pos2(right.x - 232.0, right.y - 14.0), vec2(232.0, 28.0));
    let id = Id::new("prefs_template");
    ui.painter().rect_filled(r, 8.0, page.c.field);
    ui.painter().rect_stroke(
        r,
        8.0,
        Stroke::new(0.5, page.c.field_edge),
        StrokeKind::Inside,
    );
    let inner = r.shrink2(vec2(10.0, 0.0));
    let mut child = ui.new_child(
        UiBuilder::new()
            .id_salt("prefs_template_area")
            .max_rect(inner),
    );
    let edit = egui::TextEdit::singleline(text)
        .id(id)
        .frame(Frame::NONE)
        .margin(egui::Margin::ZERO)
        .font(page.font(13.0, 400))
        .text_color(page.c.fg)
        .desired_width(inner.width())
        .min_size(inner.size())
        .align(egui::Align2::LEFT_CENTER);
    let resp = child.put(inner, edit);
    follow_focus(ui, &resp);
    // A text field shows that it has the keyboard, however it got it.
    if ui.memory(|m| m.has_focus(id)) {
        let ring = Stroke::new(3.0, page.look.ring);
        ui.painter()
            .rect_stroke(r, CornerRadius::same(8), ring, StrokeKind::Outside);
    }
    resp.changed()
}

/// The popup of the external image editor: the apps offered, the one chosen by hand, and
/// "Choose…".
fn external_editor(ui: &mut Ui, page: &Page, right: Pos2, s: &mut Settings, out: &mut PrefsOut) {
    let current = crate::platform::editor_label(&s.external_editor);
    let offered = crate::platform::EDITOR_APPS;
    let custom = !offered.iter().any(|(value, _)| *value == s.external_editor);
    let mut items: Vec<(&str, bool)> = offered
        .iter()
        .map(|(value, name)| (*name, *value == s.external_editor))
        .collect();
    if custom {
        items.push((&current, true));
    }
    items.push(("Choose…", false));
    let choose = items.len() - 1;
    match page.popup(ui, "editor", right, &current, &items).0 {
        Some(i) if i == choose => out.pick_editor_app = true,
        Some(i) if i < offered.len() && offered[i].0 != s.external_editor => {
            s.external_editor = offered[i].0.to_string();
            out.changed = true;
        }
        _ => {}
    }
}

/// The three rows a GIF adds.
fn gif_rows(ui: &mut Ui, rows: &mut Rows, page: &Page, s: &mut Settings, out: &mut PrefsOut) {
    let right = |r: Rect| pos2(r.max.x - 12.0, r.center().y);
    // A GIF has no more frames per second than the recording. The stored value stays as it
    // is, so raising the recording rate again brings it back.
    let max = s.fps.clamp(1, 30);
    let mut fps = s.effective_gif_fps();
    let r = rows.next(ui, ROW_H);
    page.label(ui, r, "GIF frame rate");
    if page.slider(
        ui,
        "gif_fps",
        right(r),
        &mut fps,
        (1, max),
        (" fps", "30 fps"),
    ) {
        s.gif_fps = fps;
        out.changed = true;
    }
    let r = rows.next(ui, ROW_H);
    page.label(ui, r, "GIF quality");
    let options = [GifQuality::High, GifQuality::Medium, GifQuality::Low].map(|q| (q, q.label()));
    out.changed |= page
        .choose(ui, "gif_quality", right(r), &mut s.gif_palette, &options)
        .0;
    let r = rows.next(ui, ROW_H);
    page.label(ui, r, "GIF size");
    out.changed |= page.slider(
        ui,
        "gif_size",
        right(r),
        &mut s.gif_size,
        (10, 100),
        ("%", "30 fps"),
    );
}

// ---------------------------------------------------------------- About

fn about_page(ui: &mut Ui, page: &Page) {
    let c = page.c;
    let line = |ui: &mut Ui, height: f32, text: &str, font: FontId, color: Color32| {
        let (_, r) = ui.allocate_space(vec2(WIN_W, height));
        widgets::text_at(ui.painter(), r.center(), text, font, color);
    };
    ui.add_space(6.0);
    let (_, r) = ui.allocate_space(vec2(WIN_W, 136.0));
    app_icon(ui.painter(), r.center(), page.look.dark);
    ui.add_space(6.0);
    let (_, r) = ui.allocate_space(vec2(WIN_W, 30.0));
    let mut job = LayoutJob::default();
    let format = TextFormat {
        extra_letter_spacing: -0.4,
        ..TextFormat::simple(page.font(26.0, 650), c.fg)
    };
    job.append("DyoSnap", 0.0, format);
    let name = ui.painter().layout_job(job);
    ui.painter()
        .galley(r.center() - name.size() / 2.0, name, c.fg);
    ui.add_space(3.0);
    line(
        ui,
        16.0,
        &format!("Version {}", env!("CARGO_PKG_VERSION")),
        page.font(13.0, 400),
        c.dim,
    );
    ui.add_space(16.0);
    for text in [
        "A lightweight, free and open-source app",
        "for screenshots and screen recordings.",
        "Nothing is ever uploaded.",
    ] {
        line(ui, 20.0, text, page.font(14.0, 400), c.fg);
    }

    ui.add_space(20.0);
    let (_, r) = ui.allocate_space(vec2(WIN_W, BUTTON_H));
    let buttons: [(&str, fn()); 3] = [
        ("Website", crate::about::website),
        ("Check for Updates", crate::about::updates),
        ("Report a Problem", crate::about::report_problem),
    ];
    let widths = buttons.map(|(name, _)| page.button_width(ui, name));
    let mut x = r.center().x - (widths.iter().sum::<f32>() + 16.0) / 2.0;
    for ((name, action), w) in buttons.into_iter().zip(widths) {
        let b = Rect::from_min_size(pos2(x, r.min.y), vec2(w, BUTTON_H));
        if page
            .button(ui, Id::new(("prefs_about", name)), b, name, true)
            .clicked()
        {
            action();
        }
        x += w + 8.0;
    }

    ui.add_space(24.0);
    line(
        ui,
        17.0,
        "© 2026 Philipp Schuler · GPL-3.0-or-later",
        page.font(12.0, 400),
        c.dim,
    );
    line(
        ui,
        17.0,
        "Provided as is, without warranty.",
        page.font(12.0, 400),
        c.dim,
    );
    ui.add_space(8.0);
    let (_, r) = ui.allocate_space(vec2(WIN_W, 15.0));
    let font = page.font(12.0, 510);
    let w = widgets::text_width(ui.painter(), "Third-Party Licenses", font.clone());
    let link = Rect::from_center_size(r.center(), vec2(w, r.height()));
    let resp = ui.interact(link, Id::new("prefs_licenses"), Sense::click());
    follow_focus(ui, &resp);
    widgets::feedback(ui.painter(), &page.look, link, 8.0, &resp);
    widgets::focus_ring(ui.painter(), &page.look, link, 8.0, &resp);
    widgets::text_at(
        ui.painter(),
        link.center(),
        "Third-Party Licenses",
        font,
        c.link,
    );
    if resp.clicked() {
        crate::about::licenses();
    }
    ui.add_space(4.0);
}

/// The flat app icon of the design, 136 points: a camera on a rounded square.
fn app_icon(p: &Painter, center: Pos2, dark: bool) {
    let rgb = Color32::from_rgb;
    let (square, camera) = if dark {
        (rgb(0x14, 0x1a, 0x30), rgb(0x86, 0xa4, 0xff))
    } else {
        (rgb(0x1f, 0x3a, 0x8c), Color32::WHITE)
    };
    // The design draws it in a box of 1024.
    let unit = APP_CAMERA.size / 1024.0;
    let origin = center - Vec2::splat(APP_CAMERA.size / 2.0);
    let at = |x: f32, y: f32| origin + vec2(x, y) * unit;
    p.rect_filled(
        Rect::from_min_max(at(100.0, 100.0), at(924.0, 924.0)),
        185.0 * unit,
        square,
    );
    if dark {
        let edge = Rect::from_min_max(at(106.0, 106.0), at(918.0, 918.0));
        p.rect_stroke(
            edge,
            179.0 * unit,
            Stroke::new(12.0 * unit, white(0.16)),
            StrokeKind::Middle,
        );
    }
    widgets::paint_icon(p, center, &APP_CAMERA, camera);
    p.circle_filled(at(512.0, 540.0), 118.0 * unit, square);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The app's font families with the system font (Linux: the one shipped), so that texts
    /// wrap as in the window.
    fn fonts() -> egui::FontDefinitions {
        let mut fonts = egui::FontDefinitions::default();
        let mut list = fonts.families[&egui::FontFamily::Proportional].clone();
        #[cfg(target_os = "macos")]
        let system = crate::platform::UI_FONT.and_then(|p| std::fs::read(p).ok());
        #[cfg(not(target_os = "macos"))]
        let system = Some(include_bytes!("../linux/fonts/InterVariable.ttf").to_vec());
        if let Some(bytes) = system {
            fonts.font_data.insert(
                "system".into(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            list.insert(0, "system".into());
        }
        for weight in [400, 510, 600, 650] {
            fonts.families.insert(widgets::family(weight), list.clone());
        }
        fonts
    }

    /// Settings that are open. macOS: the permissions are given (all allowed or not), so
    /// nothing is asked of the system.
    fn opened(_allowed: bool) -> Prefs {
        #[cfg(target_os = "macos")]
        use crate::platform::MicStatus;
        Prefs {
            open: true,
            #[cfg(target_os = "macos")]
            perms: Some((
                _allowed,
                if _allowed {
                    MicStatus::Allowed
                } else {
                    MicStatus::NotAsked
                },
            )),
            ..Prefs::default()
        }
    }

    /// Draws `tab` once. Returns the height of its contents and whether it asked for another
    /// window size.
    fn drawn(p: &mut Prefs, ctx: &egui::Context, tab: Tab, s: &mut Settings) -> (f32, bool) {
        p.tab = tab;
        let mut out = PrefsOut::default();
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), vec2(WIN_W, WINDOW_H))),
            ..Default::default()
        };
        let full = ctx.run_ui(input, |ui| {
            p.draw(ui, s, &mut out);
        });
        let resized = full.viewport_output.values().any(|v| {
            v.commands
                .iter()
                .any(|c| matches!(c, egui::ViewportCommand::InnerSize(_)))
        });
        full.drop_without_applying_deltas();
        (p.body_h, resized)
    }

    /// All tabs are as high: none asks for another size, and only the long ones scroll.
    #[test]
    fn switching_tabs_keeps_the_window_size() {
        let ctx = egui::Context::default();
        ctx.set_fonts(fonts());
        for allowed in [true, false] {
            let mut p = opened(allowed);
            for format in [VideoFormat::Mp4, VideoFormat::Gif] {
                let mut s = Settings {
                    video_format: format,
                    ..Settings::default()
                };
                for tab in TABS {
                    let (body, resized) = drawn(&mut p, &ctx, tab, &mut s);
                    let case = (tab.name(), format);
                    assert!(!resized, "{case:?}");
                    let scrolls = tab == Tab::Screenshots
                        || (tab == Tab::Video && format == VideoFormat::Gif);
                    // Linux: a note about the encoder adds a row to the Video tab.
                    #[cfg(target_os = "linux")]
                    if tab == Tab::Video && crate::platform::encoder_note().is_some() {
                        continue;
                    }
                    assert_eq!(
                        body > WINDOW_H - HEADER_H + 0.5,
                        scrolls,
                        "{case:?}: {body}"
                    );
                }
            }
        }
    }

    #[test]
    fn a_shortcut_in_words_becomes_keycaps() {
        assert_eq!(worded_caps("Super+Shift+C"), ["Super", "Shift", "C"]);
        assert_eq!(worded_caps("F5"), ["F5"]);
        assert_eq!(worded_caps("Ctrl+Page Up"), ["Ctrl", "Page Up"]);
        assert_eq!(
            worded_caps("Super+Shift+G or Print"),
            ["Super", "Shift", "G", "or", "Print"]
        );
        assert_eq!(worded_caps("Super+C, Print"), ["Super", "C", "or", "Print"]);
        // The comma and the plus as keys of their own.
        assert_eq!(worded_caps("Ctrl+,"), ["Ctrl", ","]);
        assert_eq!(
            worded_caps("Ctrl+,, Super+G"),
            ["Ctrl", ",", "or", "Super", "G"]
        );
        assert_eq!(worded_caps("Ctrl++"), ["Ctrl", "+"]);
        assert_eq!(
            worded_caps("Ctrl+Alt++, Print"),
            ["Ctrl", "Alt", "+", "or", "Print"]
        );
        assert_eq!(worded_caps("Ctrl+Num+5"), ["Ctrl", "Num", "5"]);
        // Other wordings stay as they are.
        assert_eq!(worded_caps("Ctrl+"), ["Ctrl+"]);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn keycaps_are_linux_key_names() {
        let k = Hotkey {
            cmd: true,
            alt: true,
            ctrl: false,
            shift: true,
            super_key: true,
            code: "Backspace".into(),
        };
        assert_eq!(keycaps(&k), ["Super", "Ctrl", "Alt", "Shift", "Backspace"]);
    }
}
