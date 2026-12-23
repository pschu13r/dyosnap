//! The parts of the main window that both systems use: the toast, the resize dialog and
//! the editor's shortcuts.

use super::*;

impl DyoSnap {
    /// The short note at the bottom of `rect`.
    pub(super) fn draw_toast(&mut self, ui: &mut Ui, rect: Rect, family: egui::FontFamily) {
        if let Some(t) = &self.toast {
            let galley = ui.painter().layout_no_wrap(t.text.clone(), FontId::new(14.0, family.clone()), Color32::WHITE);
            let mut size = galley.size() + vec2(28.0, 16.0);
            let btn_w = t.action.as_ref().map_or(0.0, |a| {
                let w = ui.painter().layout_no_wrap(a.label.into(), FontId::new(13.0, family.clone()), Color32::WHITE).size().x;
                w + 20.0
            });
            // The button sits under the text.
            if btn_w > 0.0 {
                size.y += 24.0 + 8.0;
            }
            let r = Rect::from_center_size(pos2(rect.center().x, rect.max.y - 34.0 - (size.y - 36.0).max(0.0) / 2.0), size);
            ui.painter().rect_filled(r, 8.0, Color32::from_black_alpha(215));
            ui.painter().galley(r.min + vec2(14.0, 8.0), galley, Color32::WHITE);
            // macOS: also without a path, so a click does not reach what lies under the toast.
            let body = (cfg!(target_os = "macos") || t.path.is_some()).then(|| ui.interact(r, Id::new("toast"), Sense::click()));
            if let Some(p) = t.path.clone()
                && let Some(body) = body
                && body.on_hover_text(format!("Show in {}", platform::FILE_MANAGER)).clicked()
            {
                platform::reveal_path(&p);
            }
            if let Some(a) = &t.action {
                let b = Rect::from_center_size(pos2(r.center().x, r.max.y - 8.0 - 12.0), vec2(btn_w, 24.0));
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
        let mut apply = None;
        let mut close = false;
        let resp = egui::Modal::new(Id::new("resize")).show(ctx, |ui| {
            ui.heading("Resize picture");
            ui.add_space(6.0);
            egui::Grid::new("rs").num_columns(2).show(ui, |ui| {
                ui.label("Width");
                if ui.add(egui::DragValue::new(&mut dlg.w).range(1..=20000).suffix(" px")).changed() && dlg.keep {
                    dlg.h = ((dlg.w as f32) * oh / ow).round().max(1.0) as u32;
                }
                ui.end_row();
                ui.label("Height");
                if ui.add(egui::DragValue::new(&mut dlg.h).range(1..=20000).suffix(" px")).changed() && dlg.keep {
                    dlg.w = ((dlg.h as f32) * ow / oh).round().max(1.0) as u32;
                }
                ui.end_row();
            });
            ui.checkbox(&mut dlg.keep, "Keep proportions");
            ui.horizontal(|ui| {
                for pct in [25u32, 50, 75] {
                    if ui.button(format!("{pct}%")).clicked() {
                        dlg.w = (ow * pct as f32 / 100.0).round() as u32;
                        dlg.h = (oh * pct as f32 / 100.0).round() as u32;
                    }
                }
            });
            ui.add_space(6.0);
            ui.horizontal(|ui| {
                if ui.button("Resize").clicked() {
                    apply = Some((dlg.w, dlg.h));
                }
                if ui.button("Cancel").clicked() {
                    close = true;
                }
            });
        });
        if let Some((w, h)) = apply {
            ed.resize = None;
            ed.apply_resize(&font, w, h);
        } else if close || resp.should_close() {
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
        let typing = if cfg!(target_os = "macos") { ctx.text_edit_focused() } else { ctx.egui_wants_keyboard_input() };
        let (save, copy) = ctx.input_mut(|i| {
            (i.consume_key(Modifiers::COMMAND, Key::S), !typing && i.events.iter().any(|e| matches!(e, egui::Event::Copy)))
        });
        if save {
            self.save_video(false);
        } else if copy {
            self.save_video(true);
        }
    }

    pub(super) fn editor_shortcuts(&mut self, ctx: &egui::Context) {
        if self.ed.is_none() {
            self.video_shortcuts(ctx);
            return;
        }
        let editing_text = self.ed.as_ref().is_some_and(|e| e.is_editing_text());
        // In the new editor the keyboard can rest on a button (Tab); only a text field
        // takes the letters then.
        let field = if cfg!(target_os = "macos") { ctx.text_edit_focused() } else { ctx.egui_wants_keyboard_input() };
        let typing = field || editing_text;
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
                i.consume_key(Modifiers::COMMAND, Key::Plus) || i.consume_key(Modifiers::COMMAND, Key::Equals),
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
