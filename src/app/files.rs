//! Opening, saving and copying pictures and videos.

use super::*;
use crate::editor::Origin;

/// The picture as the bytes of a file; the format follows the extension `ext`. `dpi`
/// is the resolution it carries (macOS, see `picture_scale`); Linux passes none.
pub(super) fn encode_image(
    img: &image::RgbaImage,
    ext: &str,
    jpeg_quality: u8,
    dpi: Option<[f32; 2]>,
) -> Result<Vec<u8>, String> {
    let ext = ext.to_lowercase();
    let mut out = std::io::Cursor::new(Vec::new());
    if ext == "jpg" || ext == "jpeg" {
        let rgb = image::DynamicImage::ImageRgba8(img.clone()).to_rgb8();
        let mut encoder = image::codecs::jpeg::JpegEncoder::new_with_quality(
            &mut out,
            jpeg_quality.clamp(10, 100),
        );
        if let Some(d) = dpi {
            let [x, y] = d.map(|v| v.round().clamp(1.0, f32::from(u16::MAX)) as u16);
            let unit = image::codecs::jpeg::PixelDensityUnit::Inches;
            encoder.set_pixel_density(image::codecs::jpeg::PixelDensity {
                density: (x, y),
                unit,
            });
        }
        encoder.encode_image(&rgb).map_err(|e| e.to_string())?;
    } else {
        let fmt = image::ImageFormat::from_extension(&ext).unwrap_or(image::ImageFormat::Png);
        img.write_to(&mut out, fmt).map_err(|e| e.to_string())?;
    }
    #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
    let mut bytes = out.into_inner();
    #[cfg(target_os = "macos")]
    if let Some(d) = dpi {
        super::picture_scale::add_png_dpi(&mut bytes, d);
    }
    Ok(bytes)
}

/// Writes the picture to the PNG file `path`, with its resolution if it has one.
fn save_png(img: &image::RgbaImage, path: &Path, dpi: Option<[f32; 2]>) -> bool {
    match dpi {
        None => img.save(path).is_ok(),
        Some(_) => encode_image(img, "png", 100, dpi)
            .is_ok_and(|bytes| std::fs::write(path, bytes).is_ok()),
    }
}

/// Writes `bytes` into a new file in `dir` named `stem.ext` (or the next free "(n)" name);
/// the file is made in one step that never overwrites or follows a link. A failed
/// write leaves no half file behind.
pub(super) fn write_new(
    dir: &Path,
    stem: &str,
    ext: &str,
    bytes: &[u8],
) -> std::io::Result<PathBuf> {
    use std::io::Write;
    let (path, mut f) = crate::settings::create_new_in(dir, stem, ext)?;
    if let Err(e) = f.write_all(bytes) {
        drop(f);
        let _ = std::fs::remove_file(&path);
        return Err(e);
    }
    Ok(path)
}

/// The file type a video is saved as: the chosen format, or without ffmpeg the type it
/// already has (then it can only be copied as it is).
pub(super) fn video_save_ext(v: &VideoView, fmt: crate::settings::VideoFormat) -> String {
    if v.ffmpeg.is_some() {
        fmt.ext().to_string()
    } else {
        v.path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("mp4")
            .to_lowercase()
    }
}

pub(super) fn short_path(p: &Path) -> String {
    let s = p.display().to_string();
    match crate::userdirs::home_dir() {
        Some(h) => {
            let h = h.display().to_string();
            if let Some(rest) = s.strip_prefix(&h) {
                format!("~{rest}")
            } else {
                s
            }
        }
        None => s,
    }
}

pub(super) fn recent_files(dir: &Path, n: usize) -> Vec<PathBuf> {
    scan_recent(dir, &["png", "jpg", "jpeg", "mp4", "mov"], n)
}

/// Newest snaps for the recent lists: pictures and videos from `save_dir`, plus videos from
/// `video_dir` when that is a different folder.
pub(super) fn recent_snaps(save_dir: &Path, video_dir: &Path, n: usize) -> Vec<PathBuf> {
    let mut v = recent_files(save_dir, n);
    if video_dir != save_dir {
        v.extend(scan_recent(video_dir, &["mp4", "mov"], n));
        v.sort_by_key(|p| std::cmp::Reverse(p.metadata().and_then(|m| m.modified()).ok()));
        v.truncate(n);
    }
    v
}

fn scan_recent(dir: &Path, exts: &[&str], n: usize) -> Vec<PathBuf> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut v: Vec<(std::time::SystemTime, PathBuf)> = rd
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let p = e.path();
            let ext = p.extension()?.to_str()?.to_lowercase();
            if !exts.contains(&ext.as_str()) {
                return None;
            }
            Some((e.metadata().ok()?.modified().ok()?, p))
        })
        .collect();
    v.sort_by_key(|a| std::cmp::Reverse(a.0));
    v.into_iter().take(n).map(|(_, p)| p).collect()
}

/// The folder a file dialog starts in. GNOME's says "Unable to find" for one that is not
/// there, as the save folder before the first save.
pub(super) fn dialog_dir(dir: &Path) -> PathBuf {
    if cfg!(target_os = "macos") {
        dir.to_path_buf()
    } else {
        make_or_nearest(dir)
    }
}

/// Makes `dir` as saving does. If that fails (a drive that is not plugged in), the nearest
/// folder above it that is there.
fn make_or_nearest(dir: &Path) -> PathBuf {
    let _ = std::fs::create_dir_all(dir);
    dir.ancestors()
        .find(|d| d.is_dir())
        .unwrap_or(dir)
        .to_path_buf()
}

/// Where the newest screenshot is kept (one file, replaced by each new capture).
pub(super) fn latest_capture_path() -> Option<PathBuf> {
    crate::userdirs::config_dir().map(|d| d.join("DyoSnap").join("latest-capture.png"))
}

/// What the last automatic copy left on the clipboard.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) enum OnClipboard {
    #[default]
    Nothing,
    Picture,
    Path,
}

/// Linux: how long a new picture waits for the focus to be copied. Later the person may
/// have copied something else, which must stay.
#[cfg(target_os = "linux")]
const FOCUS_COPY_WAIT: Duration = Duration::from_secs(3);

/// The state of the automatic copy, shared with the thread that does it.
#[derive(Default)]
pub(super) struct ClipState {
    /// Goes up with every copy started or noted; an older one's result is dropped.
    ticket: u64,
    pending: bool,
    on: OnClipboard,
    /// The clipboard's change count right after our copy.
    count: i64,
}

/// What the editor says about the clipboard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ClipStatus {
    Updating,
    Picture,
    Path,
    /// Never copied, copying failed or is switched off, or something else was copied since.
    Missing,
}

/// What `latest-capture.txt` says: the name and, unless it is from an older version, the
/// picture's scale.
pub(super) fn latest_note(text: &str) -> (String, Option<f32>) {
    let mut lines = text.lines().map(str::trim);
    let name = lines.next().unwrap_or_default().to_string();
    let ppp = lines
        .next()
        .and_then(|v| v.parse::<f32>().ok())
        .filter(|v| v.is_finite() && *v >= 1.0);
    (name, ppp)
}

pub(super) fn is_picture(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_lowercase().as_str(), "png" | "jpg" | "jpeg"))
}

/// A video file DyoSnap can play (see `open_file`).
pub(super) fn is_video(p: &Path) -> bool {
    p.extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| matches!(e.to_lowercase().as_str(), "mp4" | "mov" | "m4v"))
}

impl DyoSnap {
    pub(super) fn open_file(&mut self, ctx: &egui::Context, p: &Path) {
        if is_video(p) {
            if self.ffmpeg.is_some() {
                let name = p
                    .file_stem()
                    .and_then(|s| s.to_str())
                    .unwrap_or("Video")
                    .to_string();
                let mut v = VideoView::new(p.to_path_buf(), self.ffmpeg.clone(), name, 0.0);
                v.saved = Some(p.to_path_buf());
                v.saved_name = v.name.clone();
                // Linux: one video pixel is one screen pixel, as for pictures.
                if cfg!(target_os = "linux") {
                    self.refresh_screen();
                    v.set_recorded_area(v.size[0] as f32 / self.native_ppp, self.native_ppp);
                }
                v.seek(ctx, 0.0);
                self.fit_video_window(&v);
                self.keep_edit();
                self.open_on = None;
                self.video = Some(v);
            } else {
                platform::open_path(p);
            }
            return;
        }
        match image::open(p) {
            Ok(img) => {
                let name = if self.settings.apply_template_reopened {
                    self.settings.make_name("Screenshot")
                } else {
                    p.file_stem()
                        .and_then(|s| s.to_str())
                        .unwrap_or("Picture")
                        .to_string()
                };
                let mut ed = self.editor_from_file(&img, p, name.clone(), None);
                if p.starts_with(&self.settings.save_dir) {
                    ed.saved = Some(p.to_path_buf());
                    ed.saved_name = name;
                }
                self.set_editor(ed);
            }
            Err(e) => self.toast(format!("Could not open the picture: {e}"), None),
        }
    }

    /// Linux: sizes the window for a new picture or video of `natural` points, before it is
    /// made: `window_for` of the editor or the video, on the screen without the desktop's top
    /// bar and the window's title bar.
    pub(super) fn fit_window(&mut self, natural: Vec2, window_for: fn(Vec2, Vec2) -> (Vec2, bool)) {
        // The window may be closed, so ask the system for the screen.
        self.refresh_screen();
        let (top_bar, title_bar) = (32.0, 36.0);
        let (size, _) = window_for(natural, self.monitor - vec2(0.0, top_bar + title_bar));
        self.pending_size = Some(size);
        // Wayland places windows itself.
        self.pending_pos = None;
        // An open window would grow from where it is, maybe off the screen, and Wayland lets
        // no app move it. A window made anew is placed by the desktop.
        let open = if self.has_document() {
            self.document_size
        } else {
            Some(self.window_size())
        };
        if self.visible
            && self.select.is_none()
            && open.is_some_and(|old| size.x > old.x + 1.0 || size.y > old.y + 1.0)
        {
            self.remake = true;
        }
        self.document_size = Some(size);
        // A window that shows only Preferences is not the main window: it has a fixed size
        // below this minimum, and winit stops the app for that. The main window made in its
        // place gets its minimum from `run_linux`.
        #[cfg(target_os = "linux")]
        if self.root_prefs {
            return;
        }
        // An open window may still hold the start page's larger minimum.
        self.egui_ctx.send_viewport_cmd_to(
            ViewportId::ROOT,
            ViewportCommand::MinInnerSize(crate::editor::MIN_WINDOW),
        );
    }

    /// Sizes the window for a video (after `seek` knows its size).
    pub(super) fn fit_video_window(&mut self, v: &VideoView) {
        // macOS: the video window sizes itself (see `sync_editor_window`).
        if cfg!(target_os = "macos") {
            return;
        }
        // Unknown without ffmpeg: as large as the editor's window shape for it.
        let (_, px, ppp) = v.window_shape();
        self.fit_window(
            crate::editor::natural_size(px, ppp),
            crate::video::window_for,
        );
    }

    /// The scale of a picture that does not say. macOS: one pixel is one point, on every
    /// screen (what a file or the clipboard says is read in `picture_scale`).
    pub(super) fn unknown_ppp(&self) -> f32 {
        if cfg!(target_os = "macos") {
            1.0
        } else {
            self.native_ppp
        }
    }

    /// An editor for the picture `img` decoded from `file`. `ppp` is its scale if the caller
    /// knows it; else macOS reads the scale from the file and Linux takes the screen's.
    /// macOS: the editor also keeps the resolution of the file.
    #[cfg_attr(not(target_os = "macos"), allow(unused_variables))]
    pub(super) fn editor_from_file(
        &self,
        img: &image::DynamicImage,
        file: &Path,
        name: String,
        ppp: Option<f32>,
    ) -> Editor {
        #[cfg(target_os = "macos")]
        let ppp = ppp.or_else(|| super::picture_scale::file_scale(file));
        #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
        let mut ed = Editor::new(
            img.to_rgba8(),
            name,
            ppp.unwrap_or_else(|| self.unknown_ppp()),
        );
        #[cfg(target_os = "macos")]
        {
            ed.dpi = super::picture_scale::file_dpi(file);
        }
        ed
    }

    pub(super) fn set_editor(&mut self, mut ed: Editor) {
        // A freshly opened picture is not an edit; don't copy it again.
        self.clip_version = ed.version;
        self.clip_due = None;
        #[cfg(target_os = "linux")]
        {
            self.focus_copy = None;
        }
        // It is not on the clipboard either, until `note_clipboard` says so.
        self.note_clipboard(OnClipboard::Nothing);
        self.ed_serial += 1;
        self.open_on = None;
        if cfg!(target_os = "macos") {
            // The editor sizes the window itself (see `sync_editor_window`).
            self.pending_size = None;
            self.pending_pos = None;
        } else {
            self.fit_window(ed.doc.size() / ed.ppp, crate::editor::window_for);
        }
        self.video = None;
        if self.keep_edit() && ed.origin == Origin::Slot {
            ed.origin = Origin::Traded;
        }
        self.ed = Some(ed);
    }

    /// After each edit, put the finished picture on the clipboard (quietly, in the background).
    pub(super) fn auto_copy_edits(&mut self, ctx: &egui::Context) {
        let Some(ed) = &self.ed else {
            self.clip_due = None;
            #[cfg(target_os = "linux")]
            {
                self.focus_copy = None;
            }
            return;
        };
        // Not edited since (an edit is copied below): see `copy_on_focus`.
        #[cfg(target_os = "linux")]
        if let Some(since) = self.focus_copy
            && ed.version == self.clip_version
        {
            if since.elapsed() > FOCUS_COPY_WAIT {
                self.focus_copy = None;
                self.note_clipboard(OnClipboard::Nothing);
            } else if platform::clipboard_ready_known() && !ed.is_busy() {
                self.copy_edited(ctx);
            } else {
                ctx.request_repaint_after(Duration::from_millis(20));
            }
            return;
        }
        if ed.version == self.clip_version || ed.is_busy() {
            return;
        }
        let now = Instant::now();
        let due = *self
            .clip_due
            .get_or_insert(now + Duration::from_millis(350));
        if now < due {
            ctx.request_repaint_after(due - now);
            return;
        }
        self.copy_edited(ctx);
    }

    /// Linux: GNOME lets only the focused app copy, and a window picked in the desktop's own
    /// picker leaves DyoSnap without the focus. Copies the picture in the editor once its
    /// window has it (see `auto_copy_edits`); until then the clipboard is being updated.
    #[cfg(target_os = "linux")]
    pub(super) fn copy_on_focus(&mut self) {
        self.focus_copy = Some(Instant::now());
        if let Ok(mut s) = self.clip_state.lock() {
            s.ticket += 1;
            s.pending = true;
        }
    }

    /// Puts the finished picture on the clipboard, in the background.
    fn copy_edited(&mut self, ctx: &egui::Context) {
        let Some(ed) = &self.ed else { return };
        self.clip_due = None;
        #[cfg(target_os = "linux")]
        {
            self.focus_copy = None;
        }
        self.clip_version = ed.version;
        let doc = ed.doc.clone();
        let dpi = ed.dpi;
        let saved = if self.settings.copy_path {
            ed.saved.clone()
        } else {
            None
        };
        let image = self.settings.copy_image;
        let tiff = self.settings.clip_format == crate::settings::ClipFormat::Tiff;
        let font = self.font.clone();
        let gen_id = self
            .clip_gen
            .fetch_add(1, std::sync::atomic::Ordering::SeqCst)
            + 1;
        let gen_now = self.clip_gen.clone();
        let state = self.clip_state.clone();
        let ticket = state.lock().map_or(0, |mut s| {
            s.ticket += 1;
            s.pending = true;
            s.ticket
        });
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let img = crate::doc::render(&doc, &font, None);
            let tmp = platform::temp_file("autocopy", "png");
            // A newer edit wins: skip this one if another copy was started meanwhile.
            let written = save_png(&img, &tmp, dpi)
                && gen_now.load(std::sync::atomic::Ordering::SeqCst) == gen_id;
            let done = written
                && platform::set_clipboard(
                    if image { Some(&tmp) } else { None },
                    tiff,
                    saved.as_deref(),
                );
            let _ = std::fs::remove_file(tmp);
            if let Ok(mut s) = state.lock()
                && s.ticket == ticket
            {
                s.pending = false;
                s.on = match (done, image) {
                    (false, _) => OnClipboard::Nothing,
                    (true, true) => OnClipboard::Picture,
                    (true, false) => OnClipboard::Path,
                };
                s.count = platform::clipboard_change_count();
            }
            crate::wake(&ctx);
        });
    }

    /// Notes what the clipboard holds of the picture in the editor right now.
    pub(super) fn note_clipboard(&self, on: OnClipboard) {
        if let Ok(mut s) = self.clip_state.lock() {
            s.ticket += 1;
            s.pending = false;
            s.on = on;
            s.count = platform::clipboard_change_count();
        }
    }

    /// macOS: `clip_status` is only read while a frame is drawn, and another app's copy draws
    /// none. So while the editor is on screen, a thread looks at the clipboard's change count
    /// and asks for a frame when it moved. Call whenever that may have begun or ended.
    #[cfg(target_os = "macos")]
    pub(super) fn watch_clipboard(&mut self, ctx: &egui::Context) {
        let shown = self.ed.is_some()
            && self.visible
            && ctx.input(|i| i.viewport().minimized) != Some(true);
        if !shown {
            // The thread ends when this is gone.
            self.clip_watch = None;
        } else if self.clip_watch.is_none() {
            let alive = Arc::new(());
            let watched = Arc::downgrade(&alive);
            let mut last = platform::clipboard_change_count();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                while watched.strong_count() > 0 {
                    std::thread::sleep(Duration::from_millis(500));
                    let count = platform::clipboard_change_count();
                    if count != last {
                        last = count;
                        crate::wake(&ctx);
                    }
                }
            });
            self.clip_watch = Some(alive);
        }
    }

    pub(super) fn clip_status(&self) -> ClipStatus {
        let Some(ed) = &self.ed else {
            return ClipStatus::Missing;
        };
        let Ok(s) = self.clip_state.lock() else {
            return ClipStatus::Missing;
        };
        if ed.version != self.clip_version || ed.is_editing_text() || s.pending {
            ClipStatus::Updating
        } else if s.on == OnClipboard::Nothing || s.count != platform::clipboard_change_count() {
            ClipStatus::Missing
        } else if s.on == OnClipboard::Picture {
            ClipStatus::Picture
        } else {
            ClipStatus::Path
        }
    }

    /// Puts a PNG on the clipboard the way the settings say (image as PNG/TIFF, file path).
    pub(super) fn copy_file_to_clipboard(&self, png: &Path, saved: Option<&Path>) -> bool {
        let image = if self.settings.copy_image {
            Some(png)
        } else {
            None
        };
        let path = if self.settings.copy_path { saved } else { None };
        let tiff = self.settings.clip_format == crate::settings::ClipFormat::Tiff;
        platform::set_clipboard(image, tiff, path)
    }

    /// Writes the captured picture `src` (a PNG) into a new file `name` in `dir`, in the
    /// chosen image format. Returns the path of the file.
    pub(super) fn save_capture(&self, src: &Path, dir: &Path, name: &str) -> Option<PathBuf> {
        let ext = self.settings.format.ext();
        let bytes = match self.settings.format {
            crate::settings::ImageFormat::Png => std::fs::read(src).ok()?,
            crate::settings::ImageFormat::Jpg => {
                let img = image::open(src).ok()?;
                #[cfg(target_os = "macos")]
                let dpi = super::picture_scale::file_dpi(src);
                #[cfg(not(target_os = "macos"))]
                let dpi = None;
                encode_image(&img.to_rgba8(), ext, self.settings.jpeg_quality, dpi).ok()?
            }
        };
        write_new(dir, name, ext, &bytes).ok()
    }

    pub(super) fn save_picture(&mut self, save_as: bool) -> Option<PathBuf> {
        if save_as {
            let fmt = self.settings.format;
            let name = self.ed.as_ref()?.name.clone();
            let d = rfd::AsyncFileDialog::new()
                .set_directory(dialog_dir(&self.settings.save_dir))
                .set_file_name(format!(
                    "{}.{}",
                    crate::settings::sanitize(&name),
                    fmt.ext()
                ))
                .add_filter("Picture", &["png", "jpg", "jpeg"]);
            let ctx = self.egui_ctx.clone();
            self.spawn_dialog(&ctx, DialogKind::SaveAs, d.save_file());
            return None;
        }
        self.save_picture_at(None, true)
    }

    /// Saves the picture to `dest`, or to its usual place in the save folder.
    pub(super) fn save_picture_at(
        &mut self,
        dest_override: Option<PathBuf>,
        close: bool,
    ) -> Option<PathBuf> {
        let font = self.font.clone();
        let fmt = self.settings.format;
        let q = self.settings.jpeg_quality;
        let ed = self.ed.as_mut()?;
        ed.commit_text();
        // A chosen file (Save As) or the picture's own file is written again; a new picture
        // gets a new file in the save folder.
        let target = if let Some(d) = dest_override {
            Some(d)
        } else {
            match &ed.saved {
                Some(p)
                    if ed.saved_name == ed.name
                        && p.extension().is_some_and(|e| e == fmt.ext()) =>
                {
                    Some(p.clone())
                }
                _ => None,
            }
        };
        let img = ed.flatten(&font);
        let ext = match &target {
            Some(d) => d.extension().and_then(|e| e.to_str()).unwrap_or("png"),
            None => fmt.ext(),
        };
        let written = encode_image(&img, ext, q, ed.dpi).and_then(|bytes| match &target {
            Some(d) => std::fs::write(d, bytes)
                .map(|_| d.clone())
                .map_err(|e| e.to_string()),
            None => {
                let _ = std::fs::create_dir_all(&self.settings.save_dir);
                write_new(&self.settings.save_dir, &ed.name, fmt.ext(), &bytes)
                    .map_err(|e| e.to_string())
            }
        });
        match written {
            Ok(dest) => {
                ed.saved = Some(dest.clone());
                ed.saved_name = ed.name.clone();
                self.recent_dirty = true;
                self.tray_menu_dirty = true;
                self.toast(
                    format!("Saved to {}", short_path(&dest)),
                    Some(dest.clone()),
                );
                // Like the original: saving finishes the picture and closes the editor.
                if close {
                    let ctx = self.egui_ctx.clone();
                    self.finish_document(&ctx);
                    platform::notify("Saved", &short_path(&dest));
                }
                Some(dest)
            }
            Err(e) => {
                self.toast(format!("Could not save: {e}"), None);
                None
            }
        }
    }

    pub(super) fn copy_picture(&mut self) {
        let font = self.font.clone();
        let Some(ed) = self.ed.as_mut() else { return };
        ed.commit_text();
        let img = ed.flatten(&font);
        let dpi = ed.dpi;
        // The path needs a saved file; save first (without closing: that comes below).
        let saved = if self.settings.copy_path {
            self.save_picture_at(None, false)
        } else {
            None
        };
        let tmp = platform::temp_file("copy", "png");
        if save_png(&img, &tmp, dpi) && self.copy_file_to_clipboard(&tmp, saved.as_deref()) {
            self.toast("Copied to clipboard", saved);
            // Like Save: copying finishes the picture, it goes on in another app.
            let ctx = self.egui_ctx.clone();
            self.finish_document(&ctx);
        } else {
            self.toast("Could not copy the picture", None);
        }
        let _ = std::fs::remove_file(tmp);
    }

    pub(super) fn open_in_external_editor(&mut self) {
        let font = self.font.clone();
        let Some(ed) = self.ed.as_mut() else { return };
        ed.commit_text();
        let img = ed.flatten(&font);
        let tmp = platform::temp_file(&crate::settings::sanitize(&ed.name), "png");
        if save_png(&img, &tmp, ed.dpi) {
            platform::open_with(&self.settings.external_editor, &tmp);
        }
    }

    /// Save or Copy in the video editor. Like in the picture editor, both finish the video:
    /// the editor closes once the file is written (see `close_video_after_save`).
    pub(super) fn save_video(&mut self, then_copy: bool) {
        let dir = self.settings.video_dir.clone();
        self.save_video_to(then_copy, dir, true);
    }

    /// `close`: the person clicked Save or Copy, so the editor closes when it worked. Not for
    /// the automatic save into the video folder after a recording.
    pub(super) fn save_video_to(&mut self, then_copy: bool, dir: PathBuf, close: bool) {
        let Some(v) = &mut self.video else { return };
        if self.video_saving.is_some() {
            return;
        }
        v.stop();
        let fmt = self.settings.video_format;
        let src_ext = v
            .path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("mp4")
            .to_lowercase();
        let ext = video_save_ext(v, fmt);
        if dir == self.settings.video_dir
            && let Some(saved) = v.saved_as(&ext).map(Path::to_path_buf)
        {
            // Saved already: nothing to export, just copy and close.
            if then_copy {
                platform::copy_file_ref(&saved);
                self.toast("Copied the video file", Some(saved));
            } else if close {
                platform::notify("Saved", &short_path(&saved));
            }
            if close {
                self.close_video();
            }
            return;
        }
        let _ = std::fs::create_dir_all(&dir);
        // Reserve the name by making the file; the export then fills it. (ffmpeg opens the
        // path itself, so that last step can't take the open file.)
        let dest = match crate::settings::create_new_in(&dir, &v.name, &ext) {
            Ok((p, _)) => p,
            Err(e) => {
                self.toast(format!("Could not save the video: {e}"), None);
                return;
            }
        };
        let opts = crate::video::ExportOptions {
            trim: if v.is_trimmed() { Some(v.trim) } else { None },
            format: if v.ffmpeg.is_some() {
                fmt
            } else {
                crate::settings::VideoFormat::Mp4
            },
            // Never above the video's own rate, when it is known.
            gif_fps: v.fps.map_or(self.settings.effective_gif_fps(), |f| {
                self.settings
                    .effective_gif_fps()
                    .min(f.round().max(1.0) as u32)
            }),
            gif_palette: self.settings.gif_palette,
            gif_scale: self.settings.gif_size as f32 / 100.0,
            same_format: ext == src_ext,
            size: if v.size[0] > 0 { v.size } else { [1920, 1080] },
            fps: v.fps.map_or(30, |f| f.round().max(1.0) as u32),
            quality: self.settings.quality,
        };
        let (path, ff, name) = (v.path.clone(), v.ffmpeg.clone(), v.name.clone());
        // The export reads the recording, also when its video is closed meanwhile.
        let temp = v.temp.clone();
        let (tx, rx) = channel();
        let ctx = self.egui_ctx.clone();
        std::thread::spawn(move || {
            let res = VideoView::export(path, ff, opts, dest.clone());
            drop(temp);
            if res.is_err() {
                // No empty file for a failed export.
                let _ = std::fs::remove_file(&dest);
            }
            // With the name it was made with: the field may change while the export runs.
            let _ = tx.send(res.map(|p| (p, name)));
            // Nothing else asks for a frame: without this the result waits for the next event.
            crate::wake(&ctx);
        });
        self.video_saving = Some(rx);
        self.copy_after_save = then_copy;
        // Only this video closes: the person may have opened something else meanwhile.
        self.close_video_after_save = close.then(|| v.path.clone());
    }

    /// Takes the picture editor away, if one is open: commits typed text and keeps the picture
    /// and its shapes for "Open Latest Image" (written in the background). Every way an editor
    /// goes comes through here: closing it, another document in its place, quitting. Returns
    /// whether it was written (see `Editor::goes_into_slot`).
    pub(super) fn keep_edit(&mut self) -> bool {
        let Some(mut ed) = self.ed.take() else {
            return false;
        };
        ed.commit_text();
        let keep = ed.goes_into_slot(last_edit::has_edit());
        if keep {
            last_edit::save(&ed);
        }
        keep
    }

    /// What quitting does before the process ends.
    pub(super) fn prepare_quit(&mut self) {
        if let Some(r) = self.recording.take() {
            r.rec.cancel();
        }
        self.settings.save();
        // `exit` drops nothing: a playing video's sound would go on without DyoSnap.
        self.video = None;
        // Also a recording that ended but was not shown yet.
        self.finishing = None;
        self.handed_out.clear();
        self.keep_edit();
        last_edit::wait_for_writes();
    }

    /// Closes the document and puts the window away once it is gone (see `close_after_save`).
    pub(super) fn finish_document(&mut self, ctx: &egui::Context) {
        self.close_document(ctx);
        self.close_after_save = true;
    }

    /// Closes the picture editor and the video, keeping the edit (see `keep_edit`), and frees
    /// the picture.
    pub(super) fn close_document(&mut self, ctx: &egui::Context) {
        if let Some(v) = &mut self.video {
            v.stop();
        }
        self.keep_edit();
        self.video = None;
        self.recent_dirty = true;
        self.tray_menu_dirty = true;
        // The window may be hidden: still run a frame, so the freed texture leaves the graphics card.
        ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
        ctx.request_repaint();
    }

    /// Closes the video editor and puts the window away, as ⌘W does.
    pub(super) fn close_video(&mut self) {
        if let Some(v) = &mut self.video {
            v.stop();
        }
        self.video = None;
        self.recent_dirty = true;
        self.close_after_save = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_latest_capture_keeps_its_scale() {
        assert_eq!(
            latest_note("Screenshot 1\n2"),
            ("Screenshot 1".into(), Some(2.0))
        );
        assert_eq!(latest_note("Screenshot 1"), ("Screenshot 1".into(), None));
    }

    #[test]
    fn the_dialog_folder_exists() {
        let base = std::env::temp_dir().join(format!("dyosnap-dialog-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let new = base.join("a").join("DyoSnap");
        assert_eq!(make_or_nearest(&new), new);
        assert!(new.is_dir());
        // Nothing can be made below a file: the folder that holds it.
        std::fs::write(base.join("file"), b"").unwrap();
        assert_eq!(make_or_nearest(&base.join("file").join("x")), base);
        let _ = std::fs::remove_dir_all(&base);
    }
}
