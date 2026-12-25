//! The parts of the main window that both systems use: the toast, the resize dialog and
//! the editor's shortcuts.

use super::widgets::{Button, Look, Tone, focus_ring, font, switch};
use super::*;

/// The card of the resize dialog over the dimmed editor, for a picture of `ow` × `oh`
/// pixels. Returns the size to apply, and whether to close without one.
fn resize_dialog(
    ctx: &egui::Context,
    look: &Look,
    dlg: &mut ResizeDlg,
    (ow, oh): (f32, f32),
) -> (Option<(u32, u32)>, bool) {
    const WIDTH: f32 = 280.0;
    const GAP: f32 = 8.0;
    let mut apply = None;
    let mut cancel = false;
    let resp = egui::Modal::new(Id::new("resize"))
        .frame(look.popup_frame(18, 20))
        .show(ctx, |ui| {
            ui.set_width(WIDTH);
            ui.spacing_mut().item_spacing = Vec2::ZERO;
            ui.label(
                egui::RichText::new("Resize picture")
                    .font(font(16.0, 600))
                    .color(look.fg),
            );
            ui.add_space(12.0);
            if number_row(ui, look, "Width", &mut dlg.w) && dlg.keep {
                dlg.h = ((dlg.w as f32) * oh / ow).round().max(1.0) as u32;
            }
            ui.add_space(GAP);
            if number_row(ui, look, "Height", &mut dlg.h) && dlg.keep {
                dlg.w = ((dlg.h as f32) * ow / oh).round().max(1.0) as u32;
            }
            ui.add_space(GAP);
            let row = dialog_row(ui, look, "Keep proportions", 32.0);
            let at = Rect::from_min_size(
                pos2(row.max.x - 38.0, row.center().y - 11.0),
                vec2(38.0, 22.0),
            );
            let mut child = ui.new_child(egui::UiBuilder::new().max_rect(at));
            // What Enter must leave alone while the keyboard is on it.
            let mut on_other = switch(&mut child, look, &mut dlg.keep).has_focus();

            ui.add_space(12.0);
            let (row, _) = ui.allocate_exact_size(vec2(WIDTH, 36.0), Sense::hover());
            let w = (WIDTH - 2.0 * GAP) / 3.0;
            for (i, (pct, label)) in [(25u32, "25%"), (50, "50%"), (75, "75%")]
                .into_iter()
                .enumerate()
            {
                let r = Rect::from_min_size(
                    row.min + vec2(i as f32 * (w + GAP), 0.0),
                    vec2(w, row.height()),
                );
                let b = Button::new(label).tone(Tone::Soft).at(ui, look, r);
                on_other |= b.has_focus();
                if b.clicked() {
                    dlg.w = (ow * pct as f32 / 100.0).round() as u32;
                    dlg.h = (oh * pct as f32 / 100.0).round() as u32;
                }
            }

            ui.add_space(16.0);
            let (row, _) = ui.allocate_exact_size(vec2(WIDTH, 36.0), Sense::hover());
            let no = Button::new("Cancel").tone(Tone::Soft);
            let ok = Button::new("Resize").tone(Tone::Blue);
            let (no_w, ok_w) = (no.size(ui).x, ok.size(ui).x);
            let at = |right: f32, w: f32| {
                Rect::from_min_size(pos2(right - w, row.min.y), vec2(w, row.height()))
            };
            let no = no.at(ui, look, at(row.max.x - ok_w - GAP, no_w));
            let ok = ok.at(ui, look, at(row.max.x, ok_w));
            on_other |= no.has_focus();
            cancel = no.clicked();
            // Enter in a number field, or with the keyboard nowhere, resizes too.
            if ok.clicked() || (!on_other && ui.input(|i| i.key_pressed(Key::Enter))) {
                apply = Some((dlg.w, dlg.h));
            }
        });
    (apply, cancel || resp.should_close())
}

/// A line of the resize dialog with its label on the left.
fn dialog_row(ui: &mut Ui, look: &Look, label: &str, height: f32) -> Rect {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), height), Sense::hover());
    ui.painter().text(
        pos2(r.min.x, r.center().y),
        Align2::LEFT_CENTER,
        label,
        font(13.0, 400),
        look.fg,
    );
    r
}

/// "Width" or "Height": a number to type or drag, in pixels. True when it changed.
fn number_row(ui: &mut Ui, look: &Look, label: &str, value: &mut u32) -> bool {
    const FIELD: Vec2 = vec2(96.0, 28.0);
    const UNIT_W: f32 = 22.0;
    let row = dialog_row(ui, look, label, 32.0);
    let r = Rect::from_min_size(
        pos2(row.max.x - UNIT_W - FIELD.x, row.center().y - FIELD.y / 2.0),
        FIELD,
    );
    ui.painter().text(
        pos2(row.max.x, row.center().y),
        Align2::RIGHT_CENTER,
        "px",
        font(13.0, 400),
        look.dim,
    );
    let resp = ui
        .scope(|ui| {
            ui.spacing_mut().interact_size = FIELD;
            ui.style_mut()
                .text_styles
                .insert(egui::TextStyle::Button, font(13.0, 400));
            let v = ui.visuals_mut();
            let fill = v.extreme_bg_color;
            for w in [
                &mut v.widgets.inactive,
                &mut v.widgets.hovered,
                &mut v.widgets.active,
            ] {
                w.weak_bg_fill = fill;
                w.bg_fill = fill;
                w.corner_radius = CornerRadius::same(8);
            }
            ui.put(r, egui::DragValue::new(value).range(1..=20000))
        })
        .inner;
    // Outlined while it is typed in, also after a click.
    if resp.has_focus() {
        ui.painter()
            .rect_stroke(r, 8.0, Stroke::new(1.5, look.ring), StrokeKind::Outside);
    }
    focus_ring(ui.painter(), look, r, 8.0, &resp);
    resp.changed()
}

impl DyoSnap {
    /// The short note at the bottom of `rect`.
    pub(super) fn draw_toast(&mut self, ui: &mut Ui, rect: Rect, family: egui::FontFamily) {
        if let Some(t) = &self.toast {
            let galley = ui.painter().layout_no_wrap(
                t.text.clone(),
                FontId::new(14.0, family.clone()),
                Color32::WHITE,
            );
            let mut size = galley.size() + vec2(28.0, 16.0);
            let btn_w = t.action.as_ref().map_or(0.0, |a| {
                let w = ui
                    .painter()
                    .layout_no_wrap(
                        a.label.into(),
                        FontId::new(13.0, family.clone()),
                        Color32::WHITE,
                    )
                    .size()
                    .x;
                w + 20.0
            });
            // The button sits under the text.
            if btn_w > 0.0 {
                size.y += 24.0 + 8.0;
            }
            let r = Rect::from_center_size(
                pos2(
                    rect.center().x,
                    rect.max.y - 34.0 - (size.y - 36.0).max(0.0) / 2.0,
                ),
                size,
            );
            ui.painter()
                .rect_filled(r, 8.0, Color32::from_black_alpha(215));
            ui.painter()
                .galley(r.min + vec2(14.0, 8.0), galley, Color32::WHITE);
            // macOS: also without a path, so a click does not reach what lies under the toast.
            let body = (cfg!(target_os = "macos") || t.path.is_some())
                .then(|| ui.interact(r, Id::new("toast"), Sense::click()));
            if let Some(p) = t.path.clone()
                && let Some(body) = body
                && body
                    .on_hover_text(format!("Show in {}", platform::FILE_MANAGER))
                    .clicked()
            {
                platform::reveal_path(&p);
            }
            if let Some(a) = &t.action {
                let b = Rect::from_center_size(
                    pos2(r.center().x, r.max.y - 8.0 - 12.0),
                    vec2(btn_w, 24.0),
                );
                if ui.put(b, egui::Button::new(a.label)).clicked() {
                    (a.run)();
                }
            }
        }
    }

    pub(super) fn choose_tool(&mut self, tool: Tool) {
        self.tool = tool;
        if let Some(e) = &mut self.ed {
            e.commit_text();
            if tool != Tool::Crop {
                e.crop = None;
            }
        }
    }

    pub(super) fn resize_window(&mut self, ctx: &egui::Context) {
        let font = self.font.clone();
        let Some(ed) = &mut self.ed else { return };
        let Some(dlg) = &mut ed.resize else { return };
        let (ow, oh) = (ed.doc.base.width() as f32, ed.doc.base.height() as f32);
        let look = Look::new(widgets::system_dark(ctx));
        let (apply, close) = resize_dialog(ctx, &look, dlg, (ow, oh));
        if let Some((w, h)) = apply {
            ed.resize = None;
            ed.apply_resize(&font, w, h);
        } else if close {
            ed.resize = None;
        }
    }

    /// ⌘S and ⌘C in the video editor, as the Save and Copy buttons (and their tooltips) say.
    /// ⌘C in the file name copies the text instead.
    fn video_shortcuts(&mut self, ctx: &egui::Context) {
        if self.video.is_none() {
            return;
        }
        // In the new video window the keyboard can rest on a button (Tab); only the name
        // field takes ⌘C then.
        let typing = ctx.text_edit_focused();
        let (save, copy) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::COMMAND, Key::S),
                !typing && i.events.iter().any(|e| matches!(e, egui::Event::Copy)),
            )
        });
        if save {
            self.save_video(false);
        } else if copy {
            self.save_video(true);
        }
    }

    pub(super) fn editor_shortcuts(&mut self, ctx: &egui::Context) {
        let Some(ed) = &self.ed else {
            self.video_shortcuts(ctx);
            return;
        };
        // The resize dialog is modal: no key reaches the picture, and ⌘Z stays with its
        // number fields.
        if ed.resize.is_some() {
            return;
        }
        let editing_text = self.ed.as_ref().is_some_and(|e| e.is_editing_text());
        // In the new editor the keyboard can rest on a button (Tab); only a text field
        // takes the letters then.
        let typing = ctx.text_edit_focused() || editing_text;
        let (undo, redo, save, copy, del, esc) = ctx.input_mut(|i| {
            let redo = i.consume_key(Modifiers::COMMAND | Modifiers::SHIFT, Key::Z);
            let undo = i.consume_key(Modifiers::COMMAND, Key::Z);
            let save = i.consume_key(Modifiers::COMMAND, Key::S);
            let copy = !typing && i.events.iter().any(|e| matches!(e, egui::Event::Copy));
            let del = !typing && (i.key_pressed(Key::Delete) || i.key_pressed(Key::Backspace));
            let esc = !typing && i.key_pressed(Key::Escape);
            (undo, redo, save, copy, del, esc)
        });
        if !typing {
            let keys = [
                (Key::A, Tool::Arrow),
                (Key::R, Tool::Rect),
                (Key::L, Tool::Line),
                (Key::O, Tool::Ellipse),
                (Key::P, Tool::Pen),
                (Key::H, Tool::Highlight),
                (Key::T, Tool::Text),
                (Key::C, Tool::Callout),
                (Key::N, Tool::Step),
                (Key::B, Tool::Blur),
                (Key::X, Tool::Crop),
            ];
            for (k, t) in keys {
                if ctx.input(|i| i.key_pressed(k) && i.modifiers.is_none()) {
                    self.tool = t;
                }
            }
        }
        let (fit, zin, zout) = ctx.input_mut(|i| {
            (
                i.consume_key(Modifiers::COMMAND, Key::Num0),
                i.consume_key(Modifiers::COMMAND, Key::Plus)
                    || i.consume_key(Modifiers::COMMAND, Key::Equals),
                i.consume_key(Modifiers::COMMAND, Key::Minus),
            )
        });
        if let Some(e) = &mut self.ed {
            if fit {
                e.reset_view();
            }
            if zin {
                e.zoom_by(1.25);
            }
            if zout {
                e.zoom_by(0.8);
            }
        }
        if save {
            self.save_picture(false);
        }
        if copy {
            self.copy_picture();
        }
        let Some(ed) = &mut self.ed else { return };
        if undo && !typing {
            ed.undo();
        }
        if redo && !typing {
            ed.redo();
        }
        if del {
            ed.delete_selected();
        }
        if esc && ed.crop.is_none() {
            ed.selected = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The dialog on a context without a window, one frame per list of keys; the last
    /// frame's result.
    fn run(frames: &[&[Key]]) -> (Option<(u32, u32)>, bool) {
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        super::super::editor_style::add_fonts(&mut fonts);
        ctx.set_fonts(fonts);
        let mut dlg = ResizeDlg {
            w: 800,
            h: 600,
            keep: true,
        };
        let mut out = (None, false);
        for keys in frames {
            let events = keys
                .iter()
                .map(|&key| egui::Event::Key {
                    key,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                })
                .collect();
            let input = egui::RawInput {
                events,
                ..Default::default()
            };
            let output = ctx.run_ui(input, |ui| {
                let look = widgets::begin_style(ui, true);
                out = resize_dialog(ui.ctx(), &look, &mut dlg, (800.0, 600.0));
                widgets::end_style(ui.ctx());
            });
            output.drop_without_applying_deltas();
        }
        out
    }

    #[test]
    fn resize_dialog_keys() {
        assert_eq!(run(&[&[], &[]]), (None, false));
        assert_eq!(run(&[&[], &[Key::Enter]]), (Some((800, 600)), false));
        assert_eq!(run(&[&[], &[Key::Escape]]), (None, true));
        // Tab: Width, Height, the switch, 25%, 50%, 75%, Cancel, Resize.
        let tab: &[Key] = &[Key::Tab];
        let enter_after = |tabs: usize| {
            let mut frames: Vec<&[Key]> = vec![&[]];
            frames.extend(std::iter::repeat_n(tab, tabs));
            frames.extend([&[][..], &[Key::Enter]]);
            run(&frames)
        };
        assert_eq!(
            enter_after(1),
            (Some((800, 600)), false),
            "in a number field"
        );
        assert_eq!(enter_after(3), (None, false), "on the switch");
        assert_eq!(enter_after(4), (None, false), "on 25%");
        assert_eq!(enter_after(7), (None, true), "on Cancel");
        assert_eq!(enter_after(8), (Some((800, 600)), false), "on Resize");
    }
}
