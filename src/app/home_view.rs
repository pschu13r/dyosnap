//! The start window in the design's look, drawn with egui alone: the "…" menu, four tiles
//! with pictures (`home_art`), two more buttons and the newest snaps. macOS has a header
//! above that, with the window buttons. Linux has the window's own title bar there, so the
//! "…" button stands beside the heading, and a hint about a missing tray icon follows the
//! buttons.

use super::home_art::{self, ART, Art};
#[cfg(target_os = "macos")]
use super::widgets::drag_area;
use super::widgets::{
    ACCENT, Button, CHECK, MORE, Tone, begin_style, control, end_style, feedback, focus_ring, menu,
    paint_icon, raised, row, separator, system_dark, text_width,
};
use super::*;
use egui::Response;
use egui::epaint::{RectShape, Shadow};
use egui::text::{LayoutJob, TextFormat, TextWrapping};
use std::collections::HashMap;

/// The header, in whose middle the window buttons sit. Linux has none.
const HEADER_H: f32 = if cfg!(target_os = "macos") { 60.0 } else { 0.0 };
/// From the header (Linux: the title bar) to the heading.
const TOP: f32 = if cfg!(target_os = "macos") { 6.0 } else { 16.0 };
/// Room left and right of the page.
const SIDE: f32 = 40.0;
/// The page is no wider than in a window of the design's size.
const PAGE_W: f32 = 900.0;
const GAP: f32 = 14.0;
const THUMB_H: f32 = 128.0;
/// The pixels of a thumbnail: the widest one at two pixels per point.
const THUMB_PX: [u32; 2] = [582, 256];
const MENU_W: f32 = 250.0;

/// What the start window remembers between frames.
#[derive(Default)]
pub(super) struct HomeUi {
    /// The title bar while the page is up (see `sync_home_window`).
    #[cfg(target_os = "macos")]
    window: Option<platform::HomeWindow>,
    /// Each tile's picture, with its width in pixels and whether it is the dark one. Only
    /// the size on screen is kept.
    art: HashMap<Art, (u32, bool, TextureHandle)>,
    thumbs: Vec<Thumb>,
}

impl HomeUi {
    /// Drops the textures, so they are sent to the graphics card again (the thumbnails
    /// come back with the next scan of the recent files).
    pub(super) fn forget(&mut self) {
        self.art.clear();
        self.thumbs.clear();
    }
}

/// The small picture of one recent snap. It is made on a thread of its own.
struct Thumb {
    path: PathBuf,
    /// The file's time and size: a file saved again gets a new thumbnail.
    stamp: (Option<std::time::SystemTime>, u64),
    loading: Option<Receiver<Option<ColorImage>>>,
    tex: Option<TextureHandle>,
}

/// Scrolls to the control the keyboard just moved to.
fn reveal(ui: &Ui, resp: &Response) {
    if resp.gained_focus() {
        ui.scroll_to_rect(resp.rect.expand(6.0), None);
    }
}

/// Text on one line, cut off with "…" at `width`.
fn line(
    p: &egui::Painter,
    text: &str,
    font: FontId,
    color: Color32,
    width: f32,
) -> Arc<egui::Galley> {
    let mut job = LayoutJob::simple_singleline(text.to_string(), font, color);
    job.wrap = TextWrapping::truncate_at_width(width);
    p.layout_job(job)
}

/// Paints `galley` from `x`, its middle at `y`.
fn put(p: &egui::Painter, x: f32, y: f32, galley: Arc<egui::Galley>) {
    let at = pos2(x, y - galley.size().y / 2.0);
    p.galley(at, galley, Color32::WHITE);
}

fn is_video(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_lowercase().as_str(), "mp4" | "mov" | "m4v"))
}

fn stamp(p: &Path) -> (Option<std::time::SystemTime>, u64) {
    p.metadata()
        .map(|m| (m.modified().ok(), m.len()))
        .unwrap_or((None, 0))
}

/// The middle of the picture, or of a video's first frame, in `THUMB_PX`.
fn load_thumb(path: &Path, ffmpeg: Option<&Path>) -> Option<ColorImage> {
    let [w, h] = THUMB_PX;
    let size = [w as usize, h as usize];
    if is_video(path) {
        let fill = format!("scale={w}:{h}:force_original_aspect_ratio=increase,crop={w}:{h}");
        let out = std::process::Command::new(ffmpeg?)
            // Only this file, read as what its name says (see `video`).
            .args([
                "-hide_banner",
                "-loglevel",
                "error",
                "-protocol_whitelist",
                "file",
                "-format_whitelist",
                "mov",
                "-i",
            ])
            .arg(path)
            .args([
                "-frames:v",
                "1",
                "-an",
                "-vf",
                &fill,
                "-f",
                "rawvideo",
                "-pix_fmt",
                "rgba",
                "-",
            ])
            .stdin(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .output()
            .ok()?;
        return (out.stdout.len() == size[0] * size[1] * 4)
            .then(|| ColorImage::from_rgba_unmultiplied(size, &out.stdout));
    }
    let img = image::open(path).ok()?;
    let (iw, ih) = (img.width(), img.height());
    let (cw, ch) = if u64::from(iw) * u64::from(h) > u64::from(ih) * u64::from(w) {
        (
            (u64::from(ih) * u64::from(w) / u64::from(h)).max(1) as u32,
            ih,
        )
    } else {
        (
            iw,
            (u64::from(iw) * u64::from(h) / u64::from(w)).max(1) as u32,
        )
    };
    let small = img
        .crop_imm((iw - cw) / 2, (ih - ch) / 2, cw, ch)
        .thumbnail_exact(w, h)
        .to_rgba8();
    Some(ColorImage::from_rgba_unmultiplied(size, small.as_raw()))
}

impl DyoSnap {
    /// macOS: the start page's title bar. While a picture or video is open the editor owns
    /// the window (see `sync_editor_window`).
    #[cfg(target_os = "macos")]
    pub(super) fn sync_home_window(&mut self, frame: &eframe::Frame) {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        if self.home_ui.window.is_none()
            && let Some(RawWindowHandle::AppKit(h)) = frame
                .winit_window()
                .and_then(|w| w.window_handle().ok())
                .map(|h| h.as_raw())
        {
            // SAFETY: winit's view of the main window, on the main thread.
            self.home_ui.window = unsafe { platform::HomeWindow::new(h.ns_view) };
        }
        if self.ed.is_none()
            && self.video.is_none()
            && let Some(w) = &mut self.home_ui.window
        {
            w.apply(f64::from(HEADER_H));
        }
    }

    pub(super) fn home(&mut self, ui: &mut Ui) -> Option<Action> {
        let mut action = None;
        let look = begin_style(ui, system_dark(ui.ctx()));
        if self.recent_dirty {
            self.recent_dirty = false;
            self.recent = recent_snaps(&self.settings.save_dir, &self.settings.video_dir, 3);
            self.load_thumbs(ui.ctx());
        }
        self.take_thumbs(ui.ctx());

        let all = ui.max_rect();
        ui.painter().rect_filled(all, 0.0, look.window);
        let header = Rect::from_min_size(all.min, vec2(all.width(), HEADER_H));
        #[cfg(target_os = "macos")]
        {
            // Before the button, so it lies on top: the header moves the window, like a
            // title bar.
            if drag_area(ui, header)
                && let Some(w) = &self.mac_window
            {
                platform::title_bar_double_click(w);
            }
            // The first in the Tab order, as it is at the top.
            let r = Rect::from_min_size(
                pos2(all.max.x - 14.0 - 36.0, all.min.y + 12.0),
                vec2(36.0, 36.0),
            );
            self.more_button(ui, &look, r, &mut action);
        }

        let body = Rect::from_min_max(header.left_bottom(), all.max);
        let mut open = None;
        ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("home")
                .auto_shrink(false)
                .show(ui, |ui| {
                    open = self.page(ui, &look, &mut action);
                });
        });
        if let Some(p) = open {
            let ctx = ui.ctx().clone();
            self.open_file(&ctx, &p);
        }
        self.draw_toast(ui, all, family(400));
        end_style(ui.ctx());
        action
    }

    /// Everything below the header. Returns the recent snap that was clicked.
    fn page(&mut self, ui: &mut Ui, look: &Look, action: &mut Option<Action>) -> Option<PathBuf> {
        let origin = ui.cursor().min;
        let room = ui.available_width();
        let width = (room - 2.0 * SIDE).clamp(0.0, PAGE_W);
        let x = (origin.x + (room - width) / 2.0).round();
        let y = origin.y + TOP;
        let p = ui.painter().clone();
        // Linux: at the right end of the heading, level with it, and first in the Tab order.
        #[cfg(target_os = "linux")]
        {
            let r = Rect::from_min_size(pos2(x + width - 36.0, y - 2.0), vec2(36.0, 36.0));
            self.more_button(ui, look, r, action);
        }

        let mut heading = LayoutJob::default();
        // The design asks for bold; 650 is the heaviest weight `family` has.
        let format = TextFormat {
            font_id: font(27.0, 650),
            color: look.fg,
            extra_letter_spacing: -0.5,
            ..Default::default()
        };
        heading.append("Capture something", 0.0, format);
        put(&p, x, y + 16.0, p.layout_job(heading));
        let sub = format!(
            "Screenshots and screen recordings stay on {}. Nothing is uploaded.",
            platform::THIS_COMPUTER
        );
        put(
            &p,
            x,
            y + 44.5,
            line(&p, &sub, font(14.0, 400), look.dim, width),
        );

        // The four tiles.
        let enabled = !self.busy();
        let top = y + 73.0;
        let tile_w = (width - 3.0 * GAP) / 4.0;
        let pic_h = ((tile_w - 16.0) * ART.y / ART.x).round();
        let tiles = [
            (
                Art::Area,
                "Capture Area",
                "area",
                Action::Capture(CaptureKind::Area),
            ),
            (
                Art::FullScreen,
                "Capture Full Screen",
                "full",
                Action::Capture(CaptureKind::FullScreen),
            ),
            (
                Art::Window,
                "Capture Window",
                "window",
                Action::Capture(CaptureKind::Window),
            ),
            (Art::Record, "Record Video", "record", Action::Record),
        ];
        let keys = tiles.map(|(_, _, id, _)| self.settings.hotkey_short(id));
        // macOS: the key stands beside the name. Linux spells keys out ("Super+Shift+C"),
        // which takes a line of its own, if there is any key.
        let two_lines = cfg!(target_os = "linux") && keys.iter().any(|k| !k.is_empty());
        let tile_h = pic_h + if two_lines { 66.0 } else { 48.0 };
        for (i, ((art, label, _, a), key)) in tiles.into_iter().zip(keys).enumerate() {
            let r = Rect::from_min_size(
                pos2(x + i as f32 * (tile_w + GAP), top),
                vec2(tile_w, tile_h),
            );
            if self.tile(ui, look, r, art, label, &key, enabled).clicked() && enabled {
                *action = Some(a);
            }
        }

        // Timed capture and opening a picture.
        let top = top + tile_h + 16.0;
        let delay = self.settings.delay_secs;
        let key = self.settings.hotkey_short("timed");
        let label = format!("Timed Capture ({delay} s)");
        let mut timed = Button::new(&label)
            .tone(Tone::Card)
            .enabled(enabled)
            .id(Id::new(("home", "timed")));
        if !key.is_empty() {
            timed = timed.hint(&key);
        }
        let r = Rect::from_min_size(pos2(x, top), timed.size(ui));
        let timed = timed.at(ui, look, r);
        reveal(ui, &timed);
        if timed.clicked() {
            *action = Some(Action::Capture(CaptureKind::Timed(delay)));
        }
        let picture = Button::new("Open Picture…")
            .tone(Tone::Card)
            .id(Id::new(("home", "open")));
        let r = Rect::from_min_size(pos2(r.max.x + 10.0, top), picture.size(ui));
        let picture = picture.at(ui, look, r);
        reveal(ui, &picture);
        if picture.clicked() {
            *action = Some(Action::OpenImage);
        }

        let top = top + 36.0;
        #[cfg(target_os = "linux")]
        let top = self.tray_card(ui, look, pos2(x, top), width);

        // Recent.
        let top = top + 26.0;
        put(
            &p,
            x,
            top + 9.0,
            line(&p, "Recent", font(15.0, 650), look.fg, width),
        );
        let link = line(&p, "Open folder", font(13.0, 510), look.link, width);
        let r = Rect::from_min_size(
            pos2(x + width - link.size().x, top + 1.0),
            vec2(link.size().x, 17.0),
        );
        let resp = control(ui, Id::new(("home", "folder")), r, true)
            .on_hover_cursor(egui::CursorIcon::PointingHand);
        reveal(ui, &resp);
        feedback(&p, look, r.expand2(vec2(4.0, 1.0)), 6.0, &resp);
        put(&p, r.min.x, r.center().y, link);
        focus_ring(&p, look, r, 6.0, &resp);
        if resp.clicked() {
            *action = Some(Action::OpenFolder);
        }

        let top = top + 28.0;
        let mut open = None;
        if self.recent.is_empty() {
            put(
                &p,
                x,
                top + 9.0,
                line(&p, "Nothing saved yet.", font(13.0, 400), look.dim, width),
            );
        }
        let thumb_w = (width - 2.0 * GAP) / 3.0;
        for (i, path) in self.recent.clone().into_iter().enumerate() {
            let r = Rect::from_min_size(
                pos2(x + i as f32 * (thumb_w + GAP), top),
                vec2(thumb_w, THUMB_H + 25.0),
            );
            if self.thumb(ui, look, r, &path).clicked() {
                open = Some(path);
            }
        }

        let top = top + THUMB_H + 25.0 + 12.0;
        self.start_checkbox(ui, look, pos2(x, top));

        let end = top + 20.0 + 12.0;
        ui.allocate_rect(
            Rect::from_min_max(origin, pos2(origin.x + 1.0, end)),
            Sense::hover(),
        );
        open
    }

    /// Under the recent snaps: whether this window opens at every start (see main.rs).
    fn start_checkbox(&mut self, ui: &mut Ui, look: &Look, at: Pos2) {
        let p = ui.painter().clone();
        let label = "Show this window at every start";
        let text = line(&p, label, font(13.0, 400), look.sub, f32::INFINITY);
        let r = Rect::from_min_size(at, vec2(24.0 + text.size().x, 20.0));
        let resp = control(ui, Id::new(("home", "start")), r, true);
        reveal(ui, &resp);
        if resp.clicked() {
            self.settings.show_start_window = !self.settings.show_start_window;
            self.settings.save();
        }
        let tick = Rect::from_min_size(pos2(at.x, at.y + 2.0), vec2(16.0, 16.0));
        if self.settings.show_start_window {
            p.rect_filled(tick, 5.0, ACCENT);
            paint_icon(&p, tick.center(), &CHECK, Color32::WHITE);
        } else {
            let edge = Stroke::new(1.0, look.dim);
            p.rect_stroke(tick, 5.0, edge, StrokeKind::Inside);
        }
        feedback(&p, look, tick, 5.0, &resp);
        put(&p, tick.max.x + 8.0, r.center().y, text);
        focus_ring(&p, look, r, 6.0, &resp);
    }

    #[allow(clippy::too_many_arguments)]
    fn tile(
        &mut self,
        ui: &mut Ui,
        look: &Look,
        r: Rect,
        art: Art,
        label: &str,
        key: &str,
        enabled: bool,
    ) -> Response {
        let resp = control(ui, Id::new(("home", label)), r, enabled);
        reveal(ui, &resp);
        let p = ui.painter().clone();
        raised(&p, look, r, 22.0);
        if enabled {
            feedback(&p, look, r, 22.0, &resp);
        }

        let ppp = ui.ctx().pixels_per_point();
        let snap = |v: f32| (v * ppp).round() / ppp;
        let px = ((r.width() - 16.0) * ppp).round().max(1.0) as u32;
        // Only the full-screen picture has a backdrop that follows the system.
        let dark = look.dark && art == Art::FullScreen;
        let tex = match self.home_ui.art.get(&art) {
            Some((w, d, tex)) if (*w, *d) == (px, dark) => tex.clone(),
            _ => {
                let tex = ui.ctx().load_texture(
                    format!("home-{art:?}"),
                    home_art::draw(art, px, dark),
                    TextureOptions::LINEAR,
                );
                self.home_ui.art.insert(art, (px, dark, tex.clone()));
                tex
            }
        };
        let size = tex.size_vec2() / ppp;
        let pic = Rect::from_min_size(pos2(snap(r.min.x + 8.0), snap(r.min.y + 8.0)), size);
        let tint = if enabled {
            Color32::WHITE
        } else {
            Color32::from_white_alpha(110)
        };
        p.image(
            tex.id(),
            pic,
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
            tint,
        );

        let fg = if enabled { look.fg } else { look.disabled };
        let dim = if enabled { look.dim } else { look.disabled };
        let y = pic.max.y + 19.5;
        if cfg!(target_os = "linux") {
            // Name and key on two lines, both from the left.
            let room = r.width() - 28.0;
            put(
                &p,
                r.min.x + 16.0,
                y,
                line(&p, label, font(14.0, 600), fg, room),
            );
            if !key.is_empty() {
                // A long one ("Super+Ctrl+Alt+Shift+BackSpace") gets smaller letters and more
                // room before it is cut off: its end is the key itself.
                let room = r.width() - 24.0;
                let full = line(&p, key, font(13.0, 400), dim, f32::INFINITY).size().x;
                let size = (13.0 * (room - 2.0) / full).clamp(10.0, 13.0);
                let x = r.min.x + if size < 13.0 { 12.0 } else { 16.0 };
                put(&p, x, y + 19.0, line(&p, key, font(size, 400), dim, room));
            }
            if enabled {
                focus_ring(&p, look, r, 22.0, &resp);
            }
            return resp;
        }
        let key = line(&p, key, font(13.0, 400), dim, r.width() - 32.0);
        let key_w = key.size().x;
        // In a narrow window the two move closer to the edges before the name is cut off.
        let name_w = line(&p, label, font(14.0, 600), fg, f32::INFINITY).size().x;
        let side = ((r.width() - name_w - key_w - 4.0) / 2.0)
            .clamp(10.0, 16.0)
            .floor();
        put(
            &p,
            r.min.x + side,
            y,
            line(
                &p,
                label,
                font(14.0, 600),
                fg,
                r.width() - 2.0 * side - 4.0 - key_w,
            ),
        );
        put(&p, r.max.x - side - key_w, y, key);
        if enabled {
            focus_ring(&p, look, r, 22.0, &resp);
        }
        resp
    }

    /// A recent snap: its picture and its file name.
    fn thumb(&mut self, ui: &mut Ui, look: &Look, r: Rect, path: &Path) -> Response {
        let resp = control(ui, Id::new(("home", path)), r, true);
        reveal(ui, &resp);
        let p = ui.painter().clone();
        feedback(&p, look, r, 14.0, &resp);
        // The line around a thumbnail and its shadow, as the design has them.
        let (edge, drop) = if look.dark {
            (
                Color32::from_white_alpha(41),
                Color32::from_black_alpha(102),
            )
        } else {
            (
                Color32::from_black_alpha(51),
                Color32::from_rgba_unmultiplied(20, 24, 40, 41),
            )
        };
        let pic = Rect::from_min_size(r.min, vec2(r.width(), THUMB_H));
        let shadow = Shadow {
            offset: [0, 4],
            blur: 14,
            spread: 0,
            color: drop,
        };
        p.add(shadow.as_shape(pic, 14.0));
        p.rect_filled(pic, 14.0, look.card);
        let video = is_video(path);
        let thumb = self.home_ui.thumbs.iter().find(|t| t.path == path);
        if let Some(tex) = thumb.and_then(|t| t.tex.as_ref()) {
            // Fills the box; what is over is cut off on both sides.
            let (have, want) = (
                tex.size_vec2().x / tex.size_vec2().y,
                pic.width() / pic.height(),
            );
            let cut = if want < have {
                vec2(want / have, 1.0)
            } else {
                vec2(1.0, have / want)
            };
            let uv = Rect::from_center_size(pos2(0.5, 0.5), cut);
            p.add(RectShape::filled(pic, 14.0, Color32::WHITE).with_texture(tex.id(), uv));
        } else if !video && thumb.is_some_and(|t| t.loading.is_none()) {
            let text = line(&p, "No preview", font(13.0, 400), look.dim, pic.width());
            let x = pic.center().x - text.size().x / 2.0;
            put(&p, x, pic.center().y, text);
        }
        if video {
            let c = pic.center();
            p.circle_filled(c, 18.0, Color32::from_black_alpha(150));
            let tri = vec![
                c + vec2(-5.0, -8.0),
                c + vec2(9.0, 0.0),
                c + vec2(-5.0, 8.0),
            ];
            p.add(egui::Shape::convex_polygon(
                tri,
                Color32::WHITE,
                Stroke::NONE,
            ));
        }
        p.rect_stroke(pic, 14.0, Stroke::new(0.5, edge), StrokeKind::Outside);
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        put(
            &p,
            r.min.x + 4.0,
            pic.max.y + 16.0,
            line(&p, name, font(13.0, 400), look.sub, r.width() - 8.0),
        );
        focus_ring(&p, look, r, 14.0, &resp);
        resp
    }

    /// Starts a thumbnail for every recent file that has none yet, and forgets the others.
    fn load_thumbs(&mut self, ctx: &egui::Context) {
        let mut old = std::mem::take(&mut self.home_ui.thumbs);
        for path in &self.recent {
            let now = stamp(path);
            if let Some(i) = old.iter().position(|t| t.path == *path && t.stamp == now) {
                self.home_ui.thumbs.push(old.swap_remove(i));
                continue;
            }
            let (tx, rx) = channel();
            let (file, ffmpeg, ctx) = (path.clone(), self.ffmpeg.clone(), ctx.clone());
            std::thread::spawn(move || {
                let _ = tx.send(load_thumb(&file, ffmpeg.as_deref()));
                crate::wake(&ctx);
            });
            self.home_ui.thumbs.push(Thumb {
                path: path.clone(),
                stamp: now,
                loading: Some(rx),
                tex: None,
            });
        }
    }

    /// Takes over the thumbnails that are ready.
    fn take_thumbs(&mut self, ctx: &egui::Context) {
        for t in &mut self.home_ui.thumbs {
            let Some(rx) = &t.loading else { continue };
            match rx.try_recv() {
                Ok(img) => {
                    t.tex = img.map(|i| {
                        ctx.load_texture(
                            format!("thumb-{}", t.path.display()),
                            i,
                            TextureOptions::LINEAR,
                        )
                    });
                    t.loading = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => t.loading = None,
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
            }
        }
    }

    /// The "…" button and its menu: everything that has no button of its own on the page.
    fn more_button(&mut self, ui: &mut Ui, look: &Look, r: Rect, action: &mut Option<Action>) {
        let button = Button::new("")
            .icon(&MORE)
            .tone(Tone::Card)
            .id(Id::new(("home", "more")))
            .at(ui, look, r);
        // Linux: it scrolls with the page, so the keyboard scrolls back to it.
        if cfg!(target_os = "linux") {
            reveal(ui, &button);
        }
        let button = button.on_hover_text("More");
        // Wider for long shortcuts, which Linux spells out, so a name and its key never meet.
        let keyed = [
            ("Capture Previous Area", "previous"),
            ("Open from Clipboard", "clipboard"),
            ("Open Latest Image", "latest"),
        ];
        let widest = keyed.iter().map(|(label, id)| {
            let p = ui.painter();
            text_width(p, label, font(13.0, 400))
                + text_width(p, &self.settings.hotkey_short(id), font(13.0, 400))
        });
        // 12 on each side of a row, 24 between the two.
        let width = (widest.fold(0.0, f32::max) + 48.0).ceil().max(MENU_W);
        menu(look, &button, r, egui::RectAlign::BOTTOM_END, width, |ui| {
            let key = self.settings.hotkey_short("previous");
            let previous = "Capture Previous Area";
            if self.busy() {
                disabled_row(ui, look, previous, &key);
            } else if row(ui, look, previous, &key) {
                *action = Some(Action::Capture(CaptureKind::Previous));
            }
            separator(ui, look);
            let rows = [
                ("Open Picture…", "", Action::OpenImage),
                ("Open from Clipboard", "clipboard", Action::OpenClipboard),
                ("Open Latest Image", "latest", Action::OpenLatest),
                ("Open Saved Snaps Folder", "", Action::OpenFolder),
            ];
            for (label, id, a) in rows {
                if row(ui, look, label, &self.settings.hotkey_short(id)) {
                    *action = Some(a);
                }
            }
            separator(ui, look);
            let key = self
                .settings
                .settings_key()
                .map(|k| k.short())
                .unwrap_or_default();
            if row(ui, look, "Settings…", &key) {
                *action = Some(Action::Settings);
            }
            separator(ui, look);
            if row(ui, look, "Quit DyoSnap", "") {
                *action = Some(Action::Quit);
            }
        });
    }
}

/// Linux: the card that says why there is no tray icon, with what can be done about it.
#[cfg(target_os = "linux")]
impl DyoSnap {
    /// Draws it below `at`, `width` wide, if it is wanted. Returns its lower edge, else `at.y`.
    fn tray_card(&mut self, ui: &mut Ui, look: &Look, at: Pos2, width: f32) -> f32 {
        if !self.no_tray {
            return at.y;
        }
        let hint = self.tray_hint();
        let buttons: Vec<(Button, super::linux::ExtClick)> = hint
            .buttons
            .into_iter()
            .map(|(label, click, main)| {
                let tone = if main { Tone::Blue } else { Tone::Soft };
                let button = Button::new(label)
                    .tone(tone)
                    .enabled(!hint.busy)
                    .id(Id::new(("home", "tray", label)));
                (button, click)
            })
            .collect();
        let widths: Vec<f32> = buttons.iter().map(|(b, _)| b.size(ui).x).collect();
        let buttons_w = widths.iter().map(|w| w + 8.0).sum::<f32>();

        let p = ui.painter().clone();
        let room = (width - 34.0 - 16.0 - buttons_w - 8.0).max(120.0);
        let text = |text: String, font: FontId, color: Color32| p.layout(text, font, color, room);
        let title = text("No tray icon".into(), font(14.0, 600), look.fg);
        let mut rows = vec![text(hint.text, font(13.0, 400), look.sub)];
        if let Some(command) = hint.command {
            rows.push(text(command, FontId::monospace(12.0), look.fg));
        }
        if let Some(error) = hint.error {
            let red = if look.dark {
                Color32::from_rgb(0xff, 0x8a, 0x85)
            } else {
                Color32::from_rgb(0xb3, 0x1d, 0x16)
            };
            rows.push(text(error, font(13.0, 400), red));
        }
        let rows_h: f32 = rows.iter().map(|g| g.size().y + 4.0).sum();
        let height = (14.0 + title.size().y + rows_h + 14.0).round().max(64.0);
        let card = Rect::from_min_size(pos2(at.x, at.y + 16.0), vec2(width, height));
        raised(&p, look, card, 18.0);

        let mut y = card.min.y + 14.0;
        p.circle_filled(pos2(card.min.x + 20.0, y + title.size().y / 2.0), 4.0, RED);
        for galley in std::iter::once(title).chain(rows) {
            let h = galley.size().y;
            p.galley(pos2(card.min.x + 34.0, y), galley, Color32::WHITE);
            y += h + 4.0;
        }

        let mut x = card.max.x - 6.0 - buttons_w;
        let mut clicked = None;
        for ((button, click), w) in buttons.into_iter().zip(widths) {
            let r = Rect::from_min_size(pos2(x, card.center().y - 18.0), vec2(w, 36.0));
            let resp = button.at(ui, look, r);
            reveal(ui, &resp);
            if resp.clicked() {
                clicked = Some(click);
            }
            x += w + 8.0;
        }
        if let Some(click) = clicked {
            let ctx = ui.ctx().clone();
            self.ext_click(&ctx, click);
        }
        card.max.y
    }
}

/// A menu line that can not be chosen now (the shared menu has none).
fn disabled_row(ui: &mut Ui, look: &Look, label: &str, key: &str) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 28.0), Sense::hover());
    let p = ui.painter();
    p.text(
        pos2(r.min.x + 12.0, r.center().y),
        Align2::LEFT_CENTER,
        label,
        font(13.0, 400),
        look.disabled,
    );
    p.text(
        pos2(r.max.x - 12.0, r.center().y),
        Align2::RIGHT_CENTER,
        key,
        font(13.0, 400),
        look.disabled,
    );
}
