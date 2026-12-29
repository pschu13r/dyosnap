//! Taking screenshots and recordings: the capture jobs, choosing the record area and
//! the overlays shown while recording.

use super::*;
use std::sync::atomic::{AtomicU64, Ordering};

mod look;
#[cfg(target_os = "macos")]
pub(super) mod mac;
mod overlay;
mod rec_session;
mod select;

#[cfg(target_os = "macos")]
pub(super) use overlay::dismiss_overlays;
pub(super) use rec_session::*;
pub(super) use select::*;

/// Counts the capture jobs; see `start_capture_ex`.
static JOB_GEN: AtomicU64 = AtomicU64::new(0);

/// Set by a capture job when it ends, also a cancelled one: its `screencapture` is gone and
/// the arrow can come back (see `platform::reset_cursor`).
pub(super) static CURSOR_RESET: std::sync::atomic::AtomicBool =
    std::sync::atomic::AtomicBool::new(false);

/// What a capture job sends back.
pub(super) enum JobOut {
    /// Image files: one picture, or none if it was cancelled or failed.
    Files(Vec<PathBuf>),
    /// The frozen pictures to choose an area on, one per screen, ready to show.
    Pictures(Vec<ColorImage>),
    /// macOS, ScreenCaptureKit: the picture of the screen with these bounds. They arrive one by
    /// one, the screen under the mouse first, so its overlay does not wait for the others.
    Picture(Rect, ColorImage),
    /// macOS: no picture for the screen with these bounds. The capture goes on without it.
    Missing(Rect),
    /// macOS: ScreenCaptureKit failed. The overlay that waited for the picture goes, and the
    /// capture runs again with `screencapture`.
    Retry,
    /// Linux: the screens were shared again for a recording, or why not (see `reshare_for`).
    #[cfg(target_os = "linux")]
    Reshared(Result<(), String>),
}

/// Loads the files of `screencapture` as pictures to choose an area on; they go away.
/// Runs in the job thread: decoding 24 MB takes a while.
pub(super) fn decode_screens(files: Vec<PathBuf>) -> Vec<ColorImage> {
    let t0 = Instant::now();
    let pictures: Vec<ColorImage> = files
        .iter()
        .filter_map(|p| {
            let rgba = image::open(p).ok()?.to_rgba8();
            Some(ColorImage::from_rgba_unmultiplied(
                [rgba.width() as usize, rgba.height() as usize],
                rgba.as_raw(),
            ))
        })
        .collect();
    for p in &files {
        let _ = std::fs::remove_file(p);
    }
    log::info!(target: "dyosnap", "select: {} picture(s) decoded in {} ms", pictures.len(), t0.elapsed().as_millis());
    pictures
}

/// macOS: the pictures of the screens `indices` from ScreenCaptureKit, in this process. `each`
/// gets each one as soon as it is there.
#[cfg(target_os = "macos")]
fn sck_each(indices: &[usize], each: impl FnMut(usize, Result<ColorImage, String>)) {
    platform::capture_images_each(indices, each);
}

#[cfg(not(target_os = "macos"))]
fn sck_each(_indices: &[usize], _each: impl FnMut(usize, Result<ColorImage, String>)) {}

/// Pixels per point of the screen a capture came from: the one at `at`, the middle of what
/// was taken, else the one under the mouse. Wayland gives no mouse position; there it is
/// the first screen.
pub(super) fn capture_scale(at: Option<Pos2>) -> Option<f32> {
    let displays = platform::displays();
    let i = at
        .or_else(platform::mouse_position)
        .map_or(0, |m| platform::display_index_at(&displays, m));
    displays.get(i).map(|d| d.scale.max(1.0))
}

impl DyoSnap {
    pub(super) fn start_capture(
        &mut self,
        ctx: &egui::Context,
        kind: CaptureKind,
        for_record: bool,
    ) {
        let action = if for_record {
            Action::Record
        } else {
            Action::Capture(kind)
        };
        self.start_capture_ex(ctx, action, kind, for_record, None, true);
    }

    /// A screenshot that goes into the extra folder `n` (see `handle_capture`).
    pub(super) fn start_capture_to(
        &mut self,
        ctx: &egui::Context,
        n: u32,
        target: Option<PathBuf>,
    ) {
        self.start_capture_ex(
            ctx,
            Action::CaptureTo(n),
            CaptureKind::Area,
            false,
            target,
            true,
        );
    }

    /// What the person is choosing right now: a capture that waits for the area or the
    /// window, or the picture it takes first. None while recording or saving a recording:
    /// then no shortcut cancels anything.
    pub(super) fn choosing(&self) -> Option<Action> {
        if self.recording.is_some() || self.finishing.is_some() {
            return None;
        }
        self.select
            .as_ref()
            .map(|s| s.action)
            .or(self.job.as_ref().map(|j| j.action))
    }

    /// Cancels what is being chosen, without a window or a toast. `restart`: a new capture
    /// starts right after, so the windows are left to it.
    pub(super) fn cancel_choosing(&mut self, ctx: &egui::Context, restart: bool) {
        let had_job = self.job.is_some();
        // The thread may still send something: nobody listens any more (see `start_capture_ex`).
        if let Some(job) = self.job.take() {
            job.cancelled.store(true, Ordering::SeqCst);
            platform::cancel_capture();
        }
        let had_select = self.select.take().is_some();
        if had_select {
            platform::end_screen_session();
        }
        // Linux: the selection is the main window itself, it closes. macOS: the overlays and
        // the crosshair go away on their own; the next picture waits for them, as it does for
        // windows (see `was_visible`).
        let open = if cfg!(target_os = "linux") {
            had_select
        } else {
            had_job || had_select
        };
        if open {
            self.visible = true;
            if !restart && cfg!(target_os = "linux") {
                self.hide_window(ctx);
            }
        }
    }

    /// Linux: the share that took the frozen picture may leave the pointer out. A recording
    /// that is to show it needs a new share first: whether the pointer is in it is fixed when
    /// it starts. That runs on a thread, as a capture job, so Esc and the shortcuts cancel it.
    /// Returns true while `area` can't be recorded yet: the overlay then only shows it (see
    /// `Reshare`).
    #[cfg(target_os = "linux")]
    pub(super) fn reshare_for(&mut self, ctx: &egui::Context, area: Rect) -> bool {
        let Some(sel) = &mut self.select else {
            return false;
        };
        if sel.reshare.is_some() {
            return true;
        }
        let cursor = self.settings.capture_cursor;
        // Without ffmpeg the recording fails anyway: not after sharing again.
        if self.ffmpeg.is_none() || !platform::pointer_differs(cursor) {
            return false;
        }
        let at = area.center();
        let Some(bounds) = sel.screens.iter().map(|s| s.bounds).min_by(|a, b| {
            a.distance_sq_to_pos(at)
                .total_cmp(&b.distance_sq_to_pos(at))
        }) else {
            return false;
        };
        sel.rect = Some(area);
        sel.drag = None;
        sel.settings_open = false;
        sel.reshare = Some(Reshare::Running);
        let (tx, rx) = channel();
        let ctx2 = ctx.clone();
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let generation = JOB_GEN.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::spawn(move || {
            if stop.load(Ordering::SeqCst) {
                return;
            }
            let res = platform::restart_screen_session(cursor, bounds);
            // Cancelled meanwhile (see `cancel_choosing`): no share stays open.
            if tx.send(JobOut::Reshared(res)).is_err()
                && JOB_GEN.load(Ordering::SeqCst) == generation
            {
                platform::end_screen_session();
            }
            crate::wake(&ctx2);
        });
        self.job = Some(Job {
            action: sel.action,
            cancelled,
            rx,
            kind: CaptureKind::FullScreen,
            for_record: true,
            select_shot: false,
            target: None,
            windows: Default::default(),
            started: Instant::now(),
            indices: Vec::new(),
            pending: false,
            waiting: 0,
        });
        ctx.request_repaint();
        true
    }

    /// Linux: the new share of `reshare_for` is there, or it failed: then like any other
    /// recording that could not start.
    #[cfg(target_os = "linux")]
    pub(super) fn reshared(&mut self, ctx: &egui::Context, res: Result<(), String>) {
        match res {
            Ok(()) => {
                if let Some(sel) = &mut self.select {
                    sel.reshare = Some(Reshare::Done);
                }
                ctx.request_repaint();
            }
            Err(e) => {
                log::warn!(target: "dyosnap", "screen cast: {e}");
                self.select = None;
                self.recording_failed(ctx, format!("Could not share the screen: {e}"));
                self.leave_full_screen(ctx);
            }
        }
    }

    /// Looks for the cameras and microphones in the background, for the record options.
    pub(super) fn list_devices(&self) {
        if let Some(ff) = self.ffmpeg.clone() {
            let slot = self.devices.clone();
            std::thread::spawn(move || {
                let d = platform::list_devices(&ff);
                if let Ok(mut s) = slot.lock() {
                    *s = Some(d);
                }
            });
        }
    }

    /// `use_sck`: macOS may take the picture in this process (see `Job::pending`); false after
    /// that failed.
    pub(super) fn start_capture_ex(
        &mut self,
        ctx: &egui::Context,
        action: Action,
        kind: CaptureKind,
        for_record: bool,
        target: Option<PathBuf>,
        use_sck: bool,
    ) {
        if self.busy() {
            return;
        }
        let started = Instant::now();
        if let Some(v) = &mut self.video {
            v.stop();
        }
        // Every DyoSnap window goes away while capturing: the main window and Preferences.
        // None comes back unless the capture opens the editor (or fails). `was_visible` only
        // tells whether to wait for them to vanish before the picture is taken. Also when the
        // main window was shown without show_window, so the flag alone is not enough. macOS:
        // ask AppKit; egui reports a window that was never shown as "not covered".
        #[cfg(target_os = "macos")]
        let shown = platform::window_visible("DyoSnap");
        #[cfg(not(target_os = "macos"))]
        let shown = ctx.input(|i| i.viewport().occluded == Some(false));
        let was_visible = self.visible || self.prefs.open || shown;
        if self.prefs.open {
            // macOS: at once, not fading out, and empty, while the capture starts.
            #[cfg(target_os = "macos")]
            platform::dismiss_overlays("DyoSnap | ");
            let mut out = crate::prefs::PrefsOut::default();
            self.prefs.close(&mut out);
            self.handle_prefs_out(ctx, out);
        }
        self.hide_window(ctx);
        // Linux: an area is chosen in DyoSnap itself, on a frozen picture of the screen, as
        // for recordings. The desktop's own pickers ask for an extra click (GNOME) or offer
        // no area at all (KDE). Full-screen and timed captures go the same way, with a window
        // that takes the picture at once: on GNOME only a focused window can set the
        // clipboard without XWayland.
        #[cfg(target_os = "linux")]
        let lists_windows = platform::can_list_windows();
        #[cfg(not(target_os = "linux"))]
        let lists_windows = false;
        let linux_shot = cfg!(target_os = "linux")
            && !for_record
            && (matches!(
                kind,
                CaptureKind::Area
                    | CaptureKind::Previous
                    | CaptureKind::FullScreen
                    | CaptureKind::Timed(_)
            ) || (kind == CaptureKind::Window && lists_windows));
        // macOS: an area is chosen in the same overlay, so the crosshair and the loupe are
        // the same on both systems and the area is exact to the pixel. Window, full-screen and
        // timed captures, and "Previous" once an area is known, stay with `screencapture`.
        // Every screen is taken, so the overlay works on the one the mouse moves to as well.
        let mac_shot = cfg!(target_os = "macos")
            && !for_record
            && (kind == CaptureKind::Area
                || (kind == CaptureKind::Previous && !platform::last_area_known()));
        let select_shot = linux_shot || mac_shot;
        let displays = platform::displays();
        // macOS: the picture comes from ScreenCaptureKit, which leaves DyoSnap's own windows out
        // of it: no wait for them to vanish, and the overlay can open while the picture is taken.
        let sck = cfg!(target_os = "macos")
            && use_sck
            && (mac_shot || for_record)
            && !displays.is_empty();
        // ScreenCaptureKit: the screen under the mouse first, as its overlay is the one seen first.
        // `screencapture` writes the pictures in the order of `displays()`.
        let indices: Vec<usize> = if sck {
            let mouse =
                platform::mouse_position().map_or(0, |m| platform::display_index_at(&displays, m));
            std::iter::once(mouse)
                .chain((0..displays.len()).filter(|&i| i != mouse))
                .collect()
        } else {
            (0..displays.len()).collect()
        };
        let screens: Vec<SelScreen> = match sck {
            true => indices
                .iter()
                .filter_map(|&i| displays.get(i))
                .map(|d| SelScreen {
                    bounds: d.bounds,
                    scale: d.scale,
                    img: None,
                    tex: None,
                })
                .collect(),
            false => Vec::new(),
        };
        let bounds: Vec<Rect> = screens.iter().map(|s| s.bounds).collect();
        let waiting = screens.len();
        let sck_indices = indices.clone();
        let count = indices.len();
        let windows = Arc::new(Mutex::new(Vec::new()));
        let windows2 = windows.clone();
        if for_record {
            self.list_devices();
        }
        let (tx, rx) = channel();
        let ctx2 = ctx.clone();
        let cursor = self.settings.capture_cursor;
        let sound = self.settings.sound && !for_record;
        let cancelled = Arc::new(AtomicBool::new(false));
        let stop = cancelled.clone();
        let generation = JOB_GEN.fetch_add(1, Ordering::SeqCst) + 1;
        std::thread::spawn(move || {
            // A cancelled job (see `cancel_choosing`) has no receiver. Its files go away, and
            // so does a screen share it may have started, unless a newer job has begun since:
            // that one ends the share itself.
            let send = move |r: JobOut| {
                if let Err(e) = tx.send(r) {
                    if let JobOut::Files(files) = e.0 {
                        for p in files {
                            let _ = std::fs::remove_file(p);
                        }
                    }
                    if JOB_GEN.load(Ordering::SeqCst) == generation {
                        platform::end_screen_session();
                    }
                }
                CURSOR_RESET.store(true, Ordering::SeqCst);
                crate::wake(&ctx2);
            };
            // ScreenCaptureKit leaves our windows out of the picture: nothing to wait for.
            if was_visible && !sck {
                std::thread::sleep(Duration::from_millis(350));
            }
            if let (true, CaptureKind::Timed(s)) = (select_shot, kind) {
                std::thread::sleep(Duration::from_secs(s as u64));
            }
            if stop.load(Ordering::SeqCst) {
                return send(JobOut::Files(Vec::new()));
            }
            if sck {
                let t0 = Instant::now();
                let mut retry = false;
                sck_each(&sck_indices, |k, picture| match picture {
                    _ if retry => {}
                    Ok(img) => {
                        log::info!(target: "dyosnap", "select: ScreenCaptureKit picture {k} ready in {} ms", t0.elapsed().as_millis());
                        send(JobOut::Picture(bounds[k], img));
                    }
                    // Without the first picture there is no overlay to show: start again.
                    Err(e) if k == 0 => {
                        log::warn!(target: "dyosnap", "select: ScreenCaptureKit failed ({e}); using screencapture");
                        retry = true;
                        send(JobOut::Retry);
                    }
                    Err(e) => {
                        log::warn!(target: "dyosnap", "select: ScreenCaptureKit has no picture of screen {k} ({e}); leaving it out");
                        send(JobOut::Missing(bounds[k]));
                    }
                });
                return;
            }
            // Before the picture: DyoSnap's own window is not open yet.
            #[cfg(target_os = "linux")]
            if select_shot
                && kind == CaptureKind::Window
                && let Ok(mut w) = windows2.lock()
            {
                *w = platform::window_rects();
            }
            let _ = &windows2;
            let t0 = Instant::now();
            let r = if for_record || select_shot {
                // A frozen picture of every screen to choose the area on. Area screenshots
                // leave the mouse pointer out, as on macOS; full-screen ones follow the setting.
                // Recordings leave it out here too, else it would stand still in the picture,
                // but only where Linux can share the screens again for the video without a
                // dialog (see `reshare_for`).
                let choosing = select_shot
                    && matches!(
                        kind,
                        CaptureKind::Area | CaptureKind::Previous | CaptureKind::Window
                    );
                #[cfg(target_os = "linux")]
                let shares_again = for_record && platform::can_reshare();
                #[cfg(not(target_os = "linux"))]
                let shares_again = false;
                let files =
                    platform::capture_all_screens(count, cursor && !choosing && !shares_again);
                log::info!(target: "dyosnap", "select: screencapture took {} ms", t0.elapsed().as_millis());
                JobOut::Pictures(decode_screens(files))
            } else {
                JobOut::Files(platform::run_capture(kind, sound).into_iter().collect())
            };
            send(r);
        });
        // macOS: the overlay opens now, on the live screen, while the picture is taken: the
        // windows and their graphics are made meanwhile. It shows nothing until the picture is
        // there (see `select_overlay`).
        if sck {
            let sel = if for_record {
                Select::for_record(action, screens, started)
            } else {
                let mut sel = Select::new(action, screens, None, started);
                sel.shot = true;
                sel.target = target.clone();
                sel
            };
            self.select = Some(sel);
            ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
            crate::wake(ctx);
        }
        self.job = Some(Job {
            action,
            cancelled,
            rx,
            kind,
            for_record,
            select_shot,
            target,
            windows,
            started,
            indices,
            pending: sck,
            waiting,
        });
    }

    /// A new picture. `target`: an extra folder to save it into (and copy it), whatever
    /// "After screenshot" says: no editor opens. `area`: what was taken, in global points,
    /// where it is known.
    pub(super) fn handle_capture(
        &mut self,
        ctx: &egui::Context,
        path: PathBuf,
        target: Option<PathBuf>,
        area: Option<Rect>,
    ) {
        let name = self.settings.make_name("Screenshot");
        // The scale of the screen the picture came from, not of the screen the window was
        // last on: a snap from a normal screen shows at its real size, one from Retina too.
        let taken = capture_scale(area.map(|a| a.center()));
        // A window capture has no area: then the file of `screencapture` says it.
        #[cfg(target_os = "macos")]
        let taken = taken.or_else(|| super::picture_scale::file_scale(&path));
        let mut ppp = taken.unwrap_or(self.native_ppp);
        // "Shrink Retina snaps": store at normal (non-Retina) size.
        if self.settings.shrink_retina
            && ppp > 1.01
            && let Ok(img) = image::open(&path)
        {
            let w = (img.width() as f32 / ppp).round().max(1.0) as u32;
            let h = (img.height() as f32 / ppp).round().max(1.0) as u32;
            let small = image::imageops::resize(
                &img.to_rgba8(),
                w,
                h,
                image::imageops::FilterType::Triangle,
            );
            let _ = small.save(&path);
            ppp = 1.0;
        }
        // Every file made from the capture gets its resolution from here. `screencapture`
        // writes one itself; the own selection and the shrinking do not.
        #[cfg(target_os = "macos")]
        super::picture_scale::add_file_dpi(&path, super::picture_scale::scale_dpi(ppp));
        // Keep a copy of the newest screenshot for "Open Latest Image".
        if let Some(latest) = latest_capture_path() {
            if let Some(d) = latest.parent() {
                let _ = std::fs::create_dir_all(d);
            }
            last_edit::forget();
            if std::fs::copy(&path, &latest).is_ok() {
                // The name and, for reopening, the scale.
                let _ = std::fs::write(latest.with_extension("txt"), format!("{name}\n{ppp}"));
            }
            // An editor still open from an earlier capture is not the latest picture any more.
            if let Some(ed) = &mut self.ed {
                ed.outdate();
                // Text committed just now must not put the old picture on the clipboard.
                self.clip_version = ed.version;
            }
        }
        // "Autosave screenshots" (and the save-and-copy mode) put the capture in the folder right away.
        let mut saved = None;
        let mut save_error = None;
        if let Some(dir) = &target {
            // The folder may be gone since it was added: make it again.
            match std::fs::create_dir_all(dir) {
                Ok(()) => match self.save_capture(&path, dir, &name) {
                    Some(dest) => saved = Some(dest),
                    None => {
                        save_error = Some(format!(
                            "Could not save to {}",
                            crate::settings::dir_name(dir)
                        ))
                    }
                },
                Err(e) => save_error = Some(format!("Could not create {}: {e}", dir.display())),
            }
        } else if self.settings.autosave || self.settings.after_capture == AfterCapture::SaveAndCopy
        {
            let _ = std::fs::create_dir_all(&self.settings.save_dir);
            if let Some(dest) = self.save_capture(&path, &self.settings.save_dir, &name) {
                saved = Some(dest);
                self.recent_dirty = true;
                self.tray_menu_dirty = true;
            }
        }
        // Every capture goes straight to the clipboard, ready to paste. Also when saving
        // into an extra folder failed: then the picture is not lost.
        // Linux: for an editor that opens without the focus, not now: the X11 fallback would
        // only hold up the window (see `copy_on_focus`).
        #[cfg(target_os = "linux")]
        let opens_editor =
            target.is_none() && self.settings.after_capture == AfterCapture::OpenEditor;
        #[cfg(target_os = "linux")]
        let later = opens_editor && !platform::clipboard_ready();
        #[cfg(not(target_os = "linux"))]
        let later = false;
        let copied = !later && self.copy_file_to_clipboard(&path, saved.as_deref());
        if let Some(dir) = target {
            match (saved, save_error) {
                (Some(dest), _) => {
                    platform::notify("Saved", &dest.display().to_string());
                    self.toast(
                        format!("Saved to {}", crate::settings::dir_name(&dir)),
                        Some(dest),
                    );
                }
                (None, e) => self.toast(e.unwrap_or_default(), None),
            }
            let _ = std::fs::remove_file(&path);
            return;
        }
        match self.settings.after_capture {
            AfterCapture::OpenEditor => {
                match image::open(&path) {
                    Ok(img) => {
                        let mut ed = Editor::new(img.to_rgba8(), name.clone(), ppp);
                        ed.mark_latest_base();
                        ed.origin = crate::editor::Origin::Latest;
                        #[cfg(target_os = "macos")]
                        {
                            ed.dpi = super::picture_scale::file_dpi(&path);
                        }
                        if let Some(p) = &saved {
                            ed.saved = Some(p.clone());
                            ed.saved_name = name;
                        }
                        self.set_editor(ctx, ed);
                        // A window capture has no area: then the mouse is on what was taken.
                        self.open_on = area.or_else(|| {
                            platform::mouse_position().map(|m| Rect::from_min_size(m, Vec2::ZERO))
                        });
                        self.note_clipboard(match (copied, self.settings.copy_image) {
                            (false, _) => OnClipboard::Nothing,
                            (true, true) => OnClipboard::Picture,
                            (true, false) => OnClipboard::Path,
                        });
                        #[cfg(target_os = "linux")]
                        if !copied {
                            self.copy_on_focus();
                        }
                    }
                    Err(e) => self.toast(format!("Could not read the capture: {e}"), None),
                }
                self.show_window(ctx);
            }
            AfterCapture::SaveAndCopy => {
                if let Some(dest) = saved {
                    platform::notify("Saved", &dest.display().to_string());
                }
            }
            AfterCapture::CopyOnly => {}
        }
        let _ = std::fs::remove_file(&path);
    }
}
