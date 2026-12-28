//! The video window in its new look, always dark: a bar above the picture with the file
//! name, the picture flush below it and the timeline in a pill underneath. Window shape and
//! size are the editor's (macOS: `sync_editor_window`, Linux: `fit_window`).

use super::editor_view::{BAR_LEFT, NEW_CAPTURE_X, ViewOut};
use super::widgets::{self, Button, Glyph, Look, MORE, Tone, font};
use super::*;
use crate::editor::TOP_BAR_H;
use crate::video::{STRIP_H, THUMBNAILS};
use egui::text::{LayoutJob, TextWrapping};

const PILL_H: f32 = 64.0;
const PILL_MARGIN: f32 = 7.0;
/// The column of each side of the top bar; the file name has what is between them.
const SIDE_W: f32 = 256.0;

const PLAY: Glyph = Glyph::filled("M6.5 3.8v12.4L16.5 10z", 20.0, 22.0);
const PAUSE: Glyph = Glyph::filled("M5.5 4h3v12h-3zM11.5 4h3v12h-3z", 20.0, 22.0);

fn id(what: &str) -> Id {
    Id::new(("video", what))
}

impl DyoSnap {
    /// The whole video window.
    pub(super) fn video_window(&mut self, ui: &mut Ui, look: &Look) -> ViewOut {
        let mut out = ViewOut::default();
        let ctx = ui.ctx().clone();
        let Some(v) = &mut self.video else { return out };
        if let Some(f) = v.take_frame() {
            match &mut v.tex {
                Some(t) => t.set(f, TextureOptions::LINEAR),
                None => v.tex = Some(ctx.load_texture("video", f, TextureOptions::LINEAR)),
            }
        }
        for (i, img) in v.new_thumbnails(&ctx) {
            v.thumbs[i] =
                Some(ctx.load_texture(format!("thumbnail-{i}"), img, TextureOptions::LINEAR));
        }
        if v.tick() {
            ctx.request_repaint_after(Duration::from_millis(33));
        }

        let all = ui.max_rect();
        let top = Rect::from_min_max(all.min, pos2(all.max.x, all.min.y + TOP_BAR_H));
        let strip = Rect::from_min_max(pos2(all.min.x, all.max.y - STRIP_H), all.max);
        let mid = Rect::from_min_max(top.left_bottom(), strip.right_top());
        ui.painter().rect_filled(all, 0.0, look.stage);

        // Before the buttons, so they lie on top of it.
        out.title_double_click = widgets::drag_area(ui, top);

        // Tab goes through these from left to right, then to the timeline.
        let bar = bar_look(look);
        // The editor's button stands right of its undo capsule, which the video window has not.
        self.new_capture_button(
            ui,
            &bar,
            top.translate(vec2(-NEW_CAPTURE_X, 0.0)),
            &mut out.action,
        );
        top_light(
            ui.painter(),
            Rect::from_min_size(top.min + vec2(BAR_LEFT, 12.0), Vec2::splat(36.0)),
            0.5,
            56,
        );
        self.video_name(ui, look, top);
        self.video_buttons(ui, &bar, top, &mut out.action);
        self.video_picture(ui, look, mid);
        self.video_timeline(ui, look, strip);
        self.draw_toast(ui, mid, widgets::family(400));
        out
    }

    /// The file name, a text field after a click, with the format the video is saved as.
    fn video_name(&mut self, ui: &mut Ui, look: &Look, top: Rect) {
        let format = self.settings.video_format;
        let Some(v) = &mut self.video else { return };
        let p = ui.painter().clone();
        let ext = video_save_ext(v, format).to_uppercase();
        let chip_w = widgets::text_width(&p, &ext, font(11.0, 600)) + 12.0;
        let room = top.width() - 2.0 * SIDE_W - chip_w - 6.0;
        let mut job = LayoutJob::simple_singleline(v.name.clone(), font(13.5, 650), look.fg);
        job.wrap = TextWrapping::truncate_at_width(room);
        let galley = p.layout_job(job);
        let name_w = if v.naming {
            (galley.size().x + 40.0).max(180.0).min(room)
        } else {
            galley.size().x.max(16.0).ceil()
        };
        let y = top.center().y;
        let left = (top.center().x - (name_w + 6.0 + chip_w) / 2.0).round();
        let name_rect = Rect::from_min_size(pos2(left, y - 9.0), vec2(name_w, 18.0));
        if v.naming {
            let field = name_rect.expand2(vec2(0.0, 2.0));
            p.rect_filled(field, 6.0, Color32::from_black_alpha(90));
            p.rect_stroke(field, 6.0, Stroke::new(1.5, look.ring), StrokeKind::Outside);
            let edit = egui::TextEdit::singleline(&mut v.name)
                .id(id("file_name"))
                .frame(Frame::NONE)
                .margin(Margin::ZERO)
                .align(egui::Align2::CENTER_TOP)
                .font(font(13.5, 650))
                .text_color(look.fg)
                .desired_width(f32::INFINITY);
            let resp = ui.put(name_rect.shrink2(vec2(6.0, 0.0)), edit);
            if std::mem::take(&mut v.focus_name) {
                resp.request_focus();
            // Not `resp.has_focus()`: that is also false while another app is in front.
            } else if !ui.memory(|m| m.has_focus(resp.id)) {
                v.naming = false;
                ui.input_mut(|i| {
                    i.consume_key(Modifiers::NONE, Key::Enter);
                    i.consume_key(Modifiers::NONE, Key::Escape);
                });
            }
        } else {
            let resp = widgets::control(ui, id("name"), name_rect, true)
                .on_hover_text("File name")
                .on_hover_cursor(egui::CursorIcon::Text);
            widgets::focus_ring(&p, look, name_rect, 5.0, &resp);
            p.galley(
                pos2(name_rect.min.x, y - galley.size().y / 2.0),
                galley,
                look.fg,
            );
            if resp.clicked() {
                v.naming = true;
                v.focus_name = true;
                ui.ctx().request_repaint();
            }
        }
        let chip = Rect::from_min_size(pos2(name_rect.max.x + 6.0, y - 9.0), vec2(chip_w, 18.0));
        p.rect_filled(chip, 6.0, look.well);
        widgets::text_at(
            &p,
            chip.center(),
            ext,
            font(11.0, 600),
            Color32::from_rgb(0xb3, 0xb6, 0xbd),
        );
    }

    /// "Save as …", "Copy" and the menu, at the right end of the top bar.
    fn video_buttons(&mut self, ui: &mut Ui, look: &Look, top: Rect, action: &mut Option<Action>) {
        let saving = self.video_saving.is_some();
        let Some(v) = &self.video else { return };
        // "Save as GIF" says what the video becomes: the format is set in Settings.
        let label = if saving {
            "Saving…".to_string()
        } else {
            format!(
                "Save as {}",
                video_save_ext(v, self.settings.video_format).to_uppercase()
            )
        };
        let y = top.min.y + 12.0;
        let more = Rect::from_min_size(pos2(top.max.x - 14.0 - 36.0, y), Vec2::splat(36.0));
        let copy_button = Button::new("Copy")
            .tone(Tone::Blue)
            .padding(19.0)
            .id(id("copy"));
        let save_button = Button::new(&label)
            .padding(17.0)
            .enabled(!saving)
            .id(id("save"));
        let copy_size = copy_button.size(ui);
        let copy = Rect::from_min_size(pos2(more.min.x - 10.0 - copy_size.x, y), copy_size);
        let save_size = save_button.size(ui);
        let save = Rect::from_min_size(pos2(copy.min.x - 10.0 - save_size.x, y), save_size);

        let tip = format!(
            "Save to {} ({})",
            short_path(&self.settings.video_dir),
            crate::settings::keys_text(false, "S")
        );
        let clicked = save_button.at(ui, look, save).on_hover_text(tip).clicked();
        top_light(ui.painter(), save, 0.5, 56);
        if clicked {
            self.save_video(false);
        }
        let tip = format!(
            "Copy to the clipboard ({}). Nothing is uploaded.",
            crate::settings::keys_text(false, "C")
        );
        if copy_button.at(ui, look, copy).on_hover_text(tip).clicked() {
            self.save_video(true);
        }
        let button =
            widgets::round_button(ui, look, id("more"), more, &MORE, true).on_hover_text("More");
        top_light(ui.painter(), more, 0.5, 56);
        widgets::menu(
            look,
            &button,
            more,
            egui::RectAlign::BOTTOM_END,
            250.0,
            |ui| {
                // Save or Copy just above may have closed the video.
                let Some(v) = &self.video else { return };
                let saved = v.saved.clone();
                if let Some(path) = saved {
                    if widgets::row(ui, look, &format!("Show in {}", platform::FILE_MANAGER), "") {
                        platform::reveal_path(&path);
                    }
                    if widgets::row(ui, look, "Copy File Path", "") {
                        platform::copy_text(&path.display().to_string());
                        self.toast("Copied the file path", None);
                    }
                }
                if widgets::row(ui, look, &format!("Open in {}", platform::VIDEO_PLAYER), "")
                    && let Some(v) = &self.video
                {
                    platform::open_path(&v.file_for_player(&mut self.handed_out));
                }
                if widgets::row(ui, look, "Close", &crate::settings::keys_text(false, "W")) {
                    self.close_document(ui.ctx());
                }
                widgets::separator(ui, look);
                if widgets::row(ui, look, "Open Picture…", "") {
                    *action = Some(Action::OpenImage);
                }
                if widgets::row(ui, look, "Open Saved Snaps Folder", "") {
                    *action = Some(Action::OpenFolder);
                }
                if widgets::row(ui, look, "Settings…", &self.settings.settings_hint()) {
                    *action = Some(Action::Settings);
                }
                widgets::separator(ui, look);
                if widgets::row(ui, look, "Quit DyoSnap", "") {
                    *action = Some(Action::Quit);
                }
            },
        );
    }

    /// The picture between the bars: never larger than the area it shows was.
    fn video_picture(&mut self, ui: &mut Ui, look: &Look, mid: Rect) {
        let Some(v) = &self.video else { return };
        let p = ui.painter().with_clip_rect(mid);
        if let Some(t) = &v.tex {
            let natural = v.natural_size();
            let (fx, fy) = (mid.width() / natural.x, mid.height() / natural.y);
            let mut k = fx.min(fy).min(1.0);
            // A window made for the video is whole points: cover the rounding, so no thin
            // line of the stage shows beside it.
            if k < 1.0 && (fx - fy).abs() * natural.max_elem() < 1.5 {
                k = fx.max(fy).min(1.0);
            }
            let ppp = ui.ctx().pixels_per_point();
            let r = Rect::from_center_size(mid.center(), natural * k);
            let min = pos2((r.min.x * ppp).round() / ppp, (r.min.y * ppp).round() / ppp);
            p.image(
                t.id(),
                Rect::from_min_size(min, r.size()),
                Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        } else {
            let text = if v.preview_failed() {
                format!(
                    "The preview could not be made. You can still save the video or open it in {}.",
                    platform::VIDEO_PLAYER
                )
            } else if v.can_preview() {
                "Loading preview…".to_string()
            } else {
                format!(
                    "Preview and trimming need ffmpeg ({}). You can still save the video or open it in {}.",
                    platform::FFMPEG_HINT,
                    platform::VIDEO_PLAYER
                )
            };
            let mut job = LayoutJob::simple(text, font(15.0, 400), look.dim, mid.width() - 80.0);
            job.halign = Align::Center;
            let galley = p.layout_job(job);
            p.galley(
                pos2(mid.center().x, mid.center().y - galley.size().y / 2.0),
                galley,
                look.dim,
            );
        }
        for y in [mid.min.y, mid.max.y] {
            ui.painter().hline(
                mid.x_range(),
                y,
                Stroke::new(0.5, Color32::from_black_alpha(128)),
            );
        }
    }

    /// Play or pause, the timeline with its trim handles, and the time.
    fn video_timeline(&mut self, ui: &mut Ui, look: &Look, strip: Rect) {
        let ctx = ui.ctx().clone();
        let Some(v) = &mut self.video else { return };
        let can = v.can_preview();
        let pill = Rect::from_min_max(
            pos2(
                strip.min.x + PILL_MARGIN,
                strip.max.y - PILL_MARGIN - PILL_H,
            ),
            strip.max - Vec2::splat(PILL_MARGIN),
        );
        widgets::control(ui, id("pill"), pill, false);
        let p = ui.painter().clone();
        draw_pill(&p, pill);
        let cy = pill.center().y;

        let play = Rect::from_center_size(pos2(pill.min.x + 8.0 + 24.0, cy), Vec2::splat(48.0));
        let tip = if v.is_playing() {
            "Pause (Space)"
        } else {
            "Play (Space)"
        };
        let resp = widgets::control(ui, id("play"), play, can);
        let fill = if can {
            Color32::WHITE
        } else {
            Color32::from_white_alpha(90)
        };
        p.circle_filled(play.center(), 24.0, fill);
        if can {
            if resp.is_pointer_button_down_on() {
                p.circle_filled(play.center(), 24.0, Color32::from_black_alpha(41));
            } else if resp.hovered() {
                p.circle_filled(play.center(), 24.0, Color32::from_black_alpha(20));
            }
            widgets::focus_ring(&p, look, play, 24.0, &resp);
        }
        // With the keyboard on a button, Space presses that button instead.
        let space = ui.input(|i| i.key_pressed(Key::Space)) && !ctx.egui_wants_keyboard_input();
        let clicked = resp.on_hover_text(tip).clicked();
        if can && (clicked || space) {
            if v.is_playing() {
                v.stop();
            } else {
                v.play(&ctx);
            }
            ctx.request_repaint();
        }
        let icon = if v.is_playing() { &PAUSE } else { &PLAY };
        widgets::paint_icon(&p, play.center(), icon, Color32::from_rgb(0x17, 0x18, 0x1c));

        // The time, relative to the chosen part once it is trimmed.
        let (now, len) = if v.is_trimmed() {
            ((v.pos - v.trim.0).max(0.0), v.trim.1 - v.trim.0)
        } else {
            (v.pos, v.duration)
        };
        let time = |s: f32| record::format_elapsed(Duration::from_secs_f32(s.max(0.0)));
        let now = p.layout_no_wrap(time(now), font(15.0, 600), look.fg);
        let len = p.layout_no_wrap(format!(" / {}", time(len)), font(15.0, 400), look.dim);
        let time_w = (now.size().x + len.size().x).ceil().max(104.0);
        let right = pill.max.x - 20.0;
        let len_x = right - len.size().x;
        p.galley(
            pos2(len_x - now.size().x, cy - now.size().y / 2.0),
            now,
            look.fg,
        );
        p.galley(pos2(len_x, cy - len.size().y / 2.0), len, look.dim);

        // Without a preview there is nothing to trim or to seek in: no timeline.
        if can {
            let track = Rect::from_min_max(
                pos2(play.max.x + 14.0, cy - 28.0),
                pos2(right - time_w - 14.0, cy + 28.0),
            );
            track_input(ui, v, track);
            draw_track(&p, v, track);
        }
    }
}

/// The look of the top bar's capsules as this window's design has them: white at 12 %
/// with a light edge inside and no shadow. The shared capsule is the editor's, solid with
/// a dark edge.
fn bar_look(look: &Look) -> Look {
    Look {
        glass: Color32::from_white_alpha(31),
        edge_in: Color32::from_white_alpha(36),
        edge_out: Color32::TRANSPARENT,
        drop: Color32::TRANSPARENT,
        ..*look
    }
}

/// The light line inside the upper edge of a capsule or the pill.
fn top_light(p: &egui::Painter, r: Rect, width: f32, alpha: u8) {
    let radius = r.height() / 2.0;
    let top = Rect::from_min_size(r.min, vec2(r.width(), radius / 2.0));
    p.with_clip_rect(top).rect_stroke(
        r,
        radius,
        Stroke::new(width, Color32::from_white_alpha(alpha)),
        StrokeKind::Inside,
    );
}

/// The dark glass of the timeline's pill, mixed with the stage.
fn draw_pill(p: &egui::Painter, r: Rect) {
    let radius = r.height() / 2.0;
    let shadow = egui::epaint::Shadow {
        offset: [0, 12],
        blur: 36,
        spread: 0,
        color: Color32::from_black_alpha(89),
    };
    p.add(shadow.as_shape(r, radius));
    p.rect_filled(r, radius, Color32::from_rgb(47, 49, 57));
    p.rect_stroke(
        r,
        radius,
        Stroke::new(0.5, Color32::from_black_alpha(128)),
        StrokeKind::Outside,
    );
    p.rect_stroke(
        r,
        radius,
        Stroke::new(0.5, Color32::from_white_alpha(46)),
        StrokeKind::Inside,
    );
    top_light(p, r, 1.0, 38);
}

/// Where the time `t` is on the timeline.
fn x_of(v: &VideoView, track: Rect, t: f32) -> f32 {
    track.min.x + track.width() * (t / v.duration.max(0.001)).clamp(0.0, 1.0)
}

/// The width of a trim handle.
const HANDLE_W: f32 = 13.0;

/// The outer edges of the two trim handles: where the chosen part starts and ends, but
/// never so close that the handles overlap.
fn handle_edges(v: &VideoView, track: Rect) -> (f32, f32) {
    let (a, b) = (x_of(v, track, v.trim.0), x_of(v, track, v.trim.1));
    let width = (b - a).max(2.0 * HANDLE_W);
    let left = (a - (width - (b - a)) / 2.0)
        .min(track.max.x - width)
        .max(track.min.x);
    (left, left + width)
}

/// Which part of the timeline a drag holds: a trim handle or the playhead, and how far
/// the pointer was from the handle's edge.
#[derive(Clone, Copy, Default)]
struct Grab {
    which: u8,
    offset: f32,
}

/// A click seeks; a drag moves the playhead, or the trim handle it started on.
fn track_input(ui: &mut Ui, v: &mut VideoView, track: Rect) {
    let ctx = ui.ctx().clone();
    // Not focusable: the keyboard has nothing to do here.
    let resp = ui.interact(track, id("timeline"), Sense::CLICK | Sense::DRAG);
    let dur = v.duration.max(0.001);
    if resp.drag_started() {
        let px = ui.input(|i| i.pointer.press_origin()).map_or(0.0, |q| q.x);
        let (a, b) = handle_edges(v, track);
        // The handles lie inside the chosen part; a little outside counts too.
        let on_start = (a - 8.0..=a + 15.0).contains(&px);
        let on_end = (b - 15.0..=b + 8.0).contains(&px);
        let grab = if on_start && (!on_end || (px - a).abs() <= (px - b).abs()) {
            Grab {
                which: 1,
                offset: x_of(v, track, v.trim.0) - px,
            }
        } else if on_end {
            Grab {
                which: 2,
                offset: x_of(v, track, v.trim.1) - px,
            }
        } else {
            Grab::default()
        };
        ui.data_mut(|d| d.insert_temp(id("grab"), grab));
    }
    if (resp.dragged() || resp.clicked())
        && let Some(q) = resp.interact_pointer_pos()
    {
        let grab = if resp.clicked() {
            Grab::default()
        } else {
            ui.data(|d| d.get_temp::<Grab>(id("grab")).unwrap_or_default())
        };
        let t = ((q.x + grab.offset - track.min.x) / track.width()).clamp(0.0, 1.0) * dur;
        match grab.which {
            1 => {
                v.trim.0 = t.min(v.trim.1 - 0.2).max(0.0);
                v.seek(&ctx, v.trim.0);
            }
            2 => {
                v.trim.1 = t.max(v.trim.0 + 0.2).min(dur);
                v.seek(&ctx, v.trim.1);
            }
            _ => {
                let t = t.clamp(v.trim.0, v.trim.1);
                v.seek(&ctx, t);
            }
        }
    }
    resp.on_hover_cursor(egui::CursorIcon::ResizeHorizontal)
        .on_hover_text("Drag the handles to choose where the video starts and ends");
}

/// The small pictures, the dimmed parts outside the trim, its frame and the playhead.
fn draw_track(p: &egui::Painter, v: &VideoView, track: Rect) {
    let film = Rect::from_min_size(track.min + vec2(0.0, 4.0), vec2(track.width(), 48.0));
    let cell_w = film.width() / THUMBNAILS as f32;
    for (i, tex) in v.thumbs.iter().enumerate() {
        let cell = Rect::from_min_size(
            film.min + vec2(i as f32 * cell_w, 0.0),
            vec2(cell_w, film.height()),
        );
        let (start, end) = (
            if i == 0 { 10 } else { 0 },
            if i + 1 == THUMBNAILS { 10 } else { 0 },
        );
        let corners = CornerRadius {
            nw: start,
            sw: start,
            ne: end,
            se: end,
        };
        match tex {
            Some(t) => {
                // Fills the cell, cut at the sides or at top and bottom.
                let size = t.size_vec2();
                let k = (cell.width() / size.x).max(cell.height() / size.y);
                let part = cell.size() / (size * k);
                let uv = Rect::from_center_size(pos2(0.5, 0.5), part);
                p.add(
                    egui::epaint::RectShape::filled(cell, corners, Color32::WHITE)
                        .with_texture(t.id(), uv),
                );
            }
            None => {
                p.rect_filled(cell, corners, Color32::from_rgb(29, 33, 41));
            }
        }
        if i + 1 < THUMBNAILS {
            p.vline(
                cell.max.x - 0.25,
                cell.y_range(),
                Stroke::new(0.5, Color32::from_black_alpha(128)),
            );
        }
    }

    let (a, b) = handle_edges(v, track);
    let shade = Color32::from_rgba_unmultiplied(18, 19, 24, 184);
    if a > film.min.x {
        let r = Rect::from_min_max(film.min, pos2(a, film.max.y));
        p.rect_filled(
            r,
            CornerRadius {
                nw: 10,
                sw: 10,
                ne: 0,
                se: 0,
            },
            shade,
        );
    }
    if b < film.max.x {
        let r = Rect::from_min_max(pos2(b, film.min.y), film.max);
        p.rect_filled(
            r,
            CornerRadius {
                nw: 0,
                sw: 0,
                ne: 10,
                se: 10,
            },
            shade,
        );
    }

    // The frame around the chosen part; its thick sides are the handles.
    let (top, bottom) = (track.min.y + 1.0, track.min.y + 55.0);
    let start = Rect::from_min_max(pos2(a, top), pos2(a + HANDLE_W, bottom));
    let end = Rect::from_min_max(pos2(b - HANDLE_W, top), pos2(b, bottom));
    p.rect_filled(
        start,
        CornerRadius {
            nw: 12,
            sw: 12,
            ne: 0,
            se: 0,
        },
        Color32::WHITE,
    );
    p.rect_filled(
        end,
        CornerRadius {
            nw: 0,
            sw: 0,
            ne: 12,
            se: 12,
        },
        Color32::WHITE,
    );
    if end.min.x > start.max.x {
        for y in [top, bottom - 3.0] {
            p.rect_filled(
                Rect::from_min_max(pos2(start.max.x, y), pos2(end.min.x, y + 3.0)),
                0.0,
                Color32::WHITE,
            );
        }
    }
    let grip = Color32::from_rgb(0x6b, 0x70, 0x79);
    for x in [a + 5.0, b - 7.5] {
        p.rect_filled(
            Rect::from_min_size(pos2(x, track.center().y - 10.0), vec2(2.5, 20.0)),
            2.0,
            grip,
        );
    }

    let x = x_of(v, track, v.pos);
    let head = Rect::from_min_size(pos2(x - 2.0, track.min.y - 1.0), vec2(4.0, 58.0));
    p.rect_stroke(
        head,
        2.0,
        Stroke::new(1.0, Color32::from_black_alpha(89)),
        StrokeKind::Outside,
    );
    p.rect_filled(head, 2.0, Color32::from_rgb(0xff, 0x3b, 0x30));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trim_handles_never_overlap() {
        let mut v = VideoView::new(PathBuf::new(), None, String::new(), 12.0);
        let track = Rect::from_min_size(pos2(100.0, 0.0), vec2(600.0, 56.0));
        assert_eq!(handle_edges(&v, track), (100.0, 700.0));
        // 0.2 s are 10 points: the handles stand side by side around them.
        v.trim = (6.0, 6.2);
        assert_eq!(handle_edges(&v, track), (392.0, 418.0));
        // At an end they stay on the timeline.
        v.trim = (0.0, 0.2);
        assert_eq!(handle_edges(&v, track), (100.0, 126.0));
        v.trim = (11.8, 12.0);
        assert_eq!(handle_edges(&v, track), (674.0, 700.0));
    }
}
