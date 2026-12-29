//! Showing and hiding the main window, its size, and what Preferences asked for.

use super::*;

/// The smallest window with the start page.
pub const START_MIN: Vec2 = vec2(900.0, 440.0);

/// The size of the window with the start page until somebody chooses another. Linux has no
/// header above the page, so it needs less height.
pub const START_SIZE: Vec2 = vec2(
    980.0,
    if cfg!(target_os = "linux") {
        588.0
    } else {
        620.0
    },
);

/// Linux: the window the area is chosen in is made this size until somebody chooses another.
/// The editor that follows can keep it (KDE), and needs more height than the start page.
const SELECT_SIZE: Vec2 = vec2(980.0, 620.0);

/// Linux: what a screen is taken to lose to the desktop's panel or dock and a window's title
/// bar, in each direction (see `usable_screen`).
pub const SCREEN_MARGIN: f32 = 80.0;

/// Linux: the start page's window now has `size`, `before` in the frame before. The size to
/// save, if somebody chose it: a change within one window, and not to `opens_in`, the size the
/// app opens it in, which a small screen limits. A window's first size is not a change: the
/// screen it was limited by may not be the one it came up on. Maximized sizes don't get here.
pub(super) fn chosen_size(
    before: &mut Option<Vec2>,
    size: Vec2,
    opens_in: Vec2,
) -> Option<[f32; 2]> {
    let before = before.replace(size)?;
    let limited = (size - opens_in).abs().max_elem() <= 1.0;
    (before != size && !limited).then_some([size.x, size.y])
}

impl DyoSnap {
    pub(super) fn show_window(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "macos")]
        {
            self.put_away = false;
            if let Some(w) = &self.mac_window {
                w.restore_animation();
            }
            // macOS refuses a focus request that is older than the last click elsewhere, and
            // dates it by the last event DyoSnap got. Until a window of its own has been on
            // screen, that can be the capture shortcut, older than the click in the window
            // picker. With the window up there is a new event: `logic` asks again.
            self.ask_focus = (!platform::app_active()).then(platform::uptime);
        }
        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
        ctx.send_viewport_cmd(ViewportCommand::Focus);
        self.visible = true;
        // Wayland ignores `Focus`; there the window needs the desktop's token.
        self.raise = true;
    }

    /// Shows the window with what was just opened. macOS: a hidden window still holds its
    /// old contents (the start page), so it is painted once before it is shown.
    pub(super) fn show_document(&mut self, ctx: &egui::Context) {
        #[cfg(target_os = "macos")]
        if !self.visible && (self.ed.is_some() || self.video.is_some()) {
            self.show_after_paint = true;
            ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint();
            return;
        }
        self.show_window(ctx);
    }

    /// An extra window lost a frame after drawing it, so pictures and letters sent in that
    /// frame never reached the graphics card (a black record area with missing letters).
    /// Send them again: the screen pictures, and all letters by rebuilding the fonts.
    /// A few times at most, so a window that keeps failing can't keep the app busy.
    pub(super) fn resend_lost_uploads(&mut self, ctx: &egui::Context) {
        if !crate::take_uploads_lost() {
            return;
        }
        let tries = match &mut self.select {
            Some(sel) => {
                sel.resent += 1;
                sel.resent
            }
            None => {
                self.resent += 1;
                self.resent
            }
        };
        log::warn!(target: "dyosnap", "an extra window lost a frame; resending (try {tries})");
        if (self.select.is_some() && tries > 3) || tries > 10 {
            return;
        }
        if let Some(sel) = &mut self.select {
            for scr in &mut sel.screens {
                scr.tex = None;
            }
        }
        // Rebuild all fonts, so every letter is sent again. set_fonts would skip it (the
        // fonts did not change); setting the glyph rasterizers always rebuilds. The list
        // stays as it was: empty, eframe adds none on desktop.
        ctx.set_glyph_rasterizers(Vec::new());
        widgets::forget_icons(ctx);
        self.home_ui.forget();
        self.recent_dirty = true;
        // The main window is hidden; let it paint so the new letters reach the card.
        ctx.send_viewport_cmd(ViewportCommand::RequestPaintWhileHidden);
    }

    /// macOS: gives the main window the editor's shape and size while a picture or video is open
    /// (see `platform::EditorWindow`).
    #[cfg(target_os = "macos")]
    pub(super) fn sync_editor_window(&mut self, frame: &eframe::Frame) {
        use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        // From the start, not with the first picture: the start page may go to full screen
        // before, and the frame it had then has to be noted.
        if self.mac_window.is_none()
            && let Some(RawWindowHandle::AppKit(h)) = frame
                .winit_window()
                .and_then(|w| w.window_handle().ok())
                .map(|h| h.as_raw())
        {
            // SAFETY: winit's view of the main window, on the main thread.
            self.mac_window = unsafe { platform::EditorWindow::new(h.ns_view) };
        }
        // A picture closed with the window: the window keeps its shape while hidden, so it
        // does not flash on the way out and the next capture finds it ready.
        if self.ed.is_none() && self.video.is_none() && !self.visible {
            return;
        }
        if let Some(w) = &mut self.mac_window {
            w.set_video(self.video.is_some());
            let open = match &self.video {
                Some(v) => Some(v.window_shape()),
                None => self.ed.as_ref().map(|e| {
                    (
                        self.ed_serial,
                        [e.doc.base.width(), e.doc.base.height()],
                        e.ppp,
                    )
                }),
            };
            w.sync(open, self.open_on.take());
        }
        // After the editor, which gives the window back as it found it.
        self.sync_home_window(frame);
    }

    /// Linux: GNOME asks once whether DyoSnap may take screenshots, and only while
    /// DyoSnap's window is in front. This note lets the person do that.
    pub(super) fn permission_prompt(&mut self, ctx: &egui::Context) {
        if !self.perm_prompt || self.select.is_some() {
            return;
        }
        const TITLE: &str = "Allow screenshots";
        const TEXT_BODY: &str = "Full-screen and timed captures and screen recordings need your permission once. \
                                 Your desktop asks for it only while this window is in front.";
        let mut later = false;
        let mut allow = false;
        let id = Id::new("perm_prompt");

        // Linux: the new design's popup, light or dark like the window under it.
        #[cfg(target_os = "linux")]
        {
            use widgets::{Button, Look, Tone, font};
            let look = Look::new(self.window_theme() == egui::Theme::Dark);
            egui::Modal::new(id)
                .frame(look.popup_frame(18, 20))
                .show(ctx, |ui| {
                    let style = look.style(ui.style());
                    ui.set_style(style);
                    ui.set_width(380.0);
                    ui.label(
                        egui::RichText::new(TITLE)
                            .font(font(16.0, 600))
                            .color(look.fg),
                    );
                    ui.add_space(6.0);
                    ui.label(
                        egui::RichText::new(TEXT_BODY)
                            .font(font(13.0, 400))
                            .color(look.sub),
                    );
                    ui.add_space(16.0);
                    let ask = Button::new("Allow…")
                        .tone(Tone::Blue)
                        .enabled(!self.perm_asking);
                    let no = Button::new("Later").tone(Tone::Soft);
                    let (ask_w, no_w) = (ask.size(ui).x, no.size(ui).x);
                    let (row, _) =
                        ui.allocate_exact_size(vec2(ui.available_width(), 36.0), Sense::hover());
                    let at = |right: f32, w: f32| {
                        Rect::from_min_size(pos2(right - w, row.min.y), vec2(w, row.height()))
                    };
                    later = no
                        .at(ui, &look, at(row.max.x - ask_w - 8.0, no_w))
                        .clicked();
                    allow = ask.at(ui, &look, at(row.max.x, ask_w)).clicked();
                });
        }

        #[cfg(not(target_os = "linux"))]
        {
            // At the top, so it stays off the middle of the window.
            let area = egui::Modal::default_area(id).anchor(Align2::CENTER_TOP, vec2(0.0, 12.0));
            egui::Modal::new(id).area(area).show(ctx, |ui| {
                ui.set_width(380.0);
                ui.label(egui::RichText::new(TITLE).size(16.0).strong().color(TEXT));
                ui.add_space(6.0);
                ui.label(TEXT_BODY);
                ui.add_space(12.0);
                ui.horizontal(|ui| {
                    let ask =
                        egui::Button::new(egui::RichText::new("Allow…").color(Color32::WHITE))
                            .fill(BLUE);
                    allow = ui.add_enabled(!self.perm_asking, ask).clicked();
                    later = ui.button("Later").clicked();
                });
            });
        }

        if allow {
            self.perm_asking = true;
            let tx = self._tx.clone();
            let ctx = ctx.clone();
            std::thread::spawn(move || {
                let ok = platform::ask_screenshot_permission() && platform::screenshot_allowed();
                let _ = tx.send(AppEvent::Permission(ok));
                ctx.request_repaint();
            });
        }
        if later {
            self.perm_prompt = false;
        }
    }

    /// Puts the window away once its picture or video is closed (see `close_after_save`).
    /// Without a menu-bar icon it stays, with the start page.
    pub(super) fn put_away_closed(&mut self, ctx: &egui::Context) {
        if !std::mem::take(&mut self.close_after_save) {
            return;
        }
        #[cfg(target_os = "linux")]
        let can_hide = self.tray.is_some() || self.no_tray;
        #[cfg(not(target_os = "linux"))]
        let can_hide = self.tray.is_some();
        if can_hide {
            self.hide_window(ctx);
        }
    }

    pub(super) fn hide_window(&mut self, ctx: &egui::Context) {
        ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        // macOS: the command is carried out after this frame is on the screen. The window
        // must be gone before that: after a close the frame already shows the start page.
        #[cfg(target_os = "macos")]
        if let Some(w) = &self.mac_window {
            w.take_off_screen();
            self.put_away = true;
        }
        // Wayland can't hide a window: it is closed. `logic` does that in the next frame
        // (see there). main.rs keeps the app running and opens the window again when it is
        // needed (see `wants_window`), in the size it had.
        #[cfg(target_os = "linux")]
        if self.visible {
            self.settings.save();
            ctx.request_repaint();
        }
        self.visible = false;
    }

    /// What the Preferences window asked for.
    pub(super) fn handle_prefs_out(&mut self, ctx: &egui::Context, out: crate::prefs::PrefsOut) {
        if out.configure_keys
            && let Some(h) = &self.hotkeys
        {
            h.configure();
        }
        if out.capture_started {
            // Let the next key press reach the settings window instead of starting a capture.
            self.unregister_hotkeys();
        }
        if out.changed {
            // Every window takes a newly chosen light or dark with its next frame.
            platform::set_appearance(self.settings.appearance.dark());
            ctx.request_repaint();
            ctx.request_repaint_of(egui::ViewportId::ROOT);
            self.settings.save();
            self.tray_menu_dirty = true;
        }
        if out.save_dir_changed {
            self.recent_dirty = true;
        }
        if test_env("LS_TEST_DIALOG") && self.prefs.open && !self.test_dialog_done {
            self.test_dialog_done = true;
            let d = rfd::AsyncFileDialog::new().set_directory(dialog_dir(&self.settings.save_dir));
            self.spawn_dialog(ctx, DialogKind::SaveDir, d.pick_folder());
        }
        if out.pick_save_dir {
            let d = rfd::AsyncFileDialog::new().set_directory(dialog_dir(&self.settings.save_dir));
            self.spawn_dialog(ctx, DialogKind::SaveDir, d.pick_folder());
        }
        if out.pick_video_dir {
            let d = rfd::AsyncFileDialog::new().set_directory(dialog_dir(&self.settings.video_dir));
            self.spawn_dialog(ctx, DialogKind::VideoDir, d.pick_folder());
        }
        if out.pick_extra_dir {
            let d = rfd::AsyncFileDialog::new().set_directory(dialog_dir(&self.settings.save_dir));
            self.spawn_dialog(ctx, DialogKind::ExtraDir, d.pick_folder());
        }
        if out.pick_editor_app {
            let d = rfd::AsyncFileDialog::new()
                .set_directory(dialog_dir(Path::new(platform::EDITOR_DIR)))
                .add_filter("Application", &[platform::EDITOR_EXT]);
            // Without one, KDE's dialog is headed "xdg-desktop-portal-kde".
            #[cfg(target_os = "linux")]
            let d = d.set_title("Choose an Editor");
            self.spawn_dialog(ctx, DialogKind::EditorApp, d.pick_file());
        }
        if (out.hotkeys_changed || out.capture_ended) && self.prefs.capturing.is_none() {
            self.register_hotkeys();
        }
    }

    /// The size of the main window as a normal window: the last one it had, or the default.
    /// Linux: the editor's or video window's own while one is open, else the start page's.
    /// Never below the window's minimum: Wayland does not enforce it on a new window, and a
    /// smaller size may have been saved from the Preferences window.
    pub fn window_size(&self) -> Vec2 {
        if cfg!(target_os = "linux")
            && self.has_document()
            && let Some(size) = self.document_size
        {
            return size.max(crate::editor::MIN_WINDOW);
        }
        self.settings
            .window_size
            .map(|[w, h]| vec2(w, h).max(START_MIN))
            .unwrap_or(if self.select.is_some() {
                SELECT_SIZE
            } else {
                START_SIZE
            })
    }

    /// Whether a picture or video is open.
    pub fn has_document(&self) -> bool {
        self.ed.is_some() || self.video.is_some()
    }

    /// Linux: take the screen size and scale from the system. While the window is closed,
    /// egui knows neither, and the defaults are the Mac's (a Retina screen).
    pub(super) fn refresh_screen(&mut self) {
        if cfg!(target_os = "linux")
            && let Some(d) = platform::displays().first()
            && d.bounds.width() > 100.0
        {
            self.monitor = d.bounds.size();
            self.native_ppp = d.scale.max(1.0);
        }
    }

    /// A `screencapture` ended or the selection overlay closed: the arrow comes back at once
    /// and again a moment later, once the overlay window is gone. Not while a new selection
    /// is open: it sets its own cursor.
    pub(super) fn reset_cursor_after_capture(&mut self, ctx: &egui::Context) {
        let open = self.select.is_some();
        let closed = std::mem::replace(&mut self.select_was_open, open) && !open;
        if capture::CURSOR_RESET.swap(false, std::sync::atomic::Ordering::SeqCst) || closed {
            // At once, so no crosshair flashes, and once more when the overlay is surely gone.
            if !open {
                platform::reset_cursor();
            }
            self.cursor_reset_at = Some(Instant::now() + Duration::from_millis(150));
        }
        if let Some(t) = self.cursor_reset_at {
            let left = t.saturating_duration_since(Instant::now());
            if !left.is_zero() {
                ctx.request_repaint_after(left);
            } else {
                self.cursor_reset_at = None;
                if !open {
                    platform::reset_cursor();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_size_somebody_chose_is_saved() {
        // 1400 x 800 is wanted, the screen has room for 880 x 460 only.
        let opens_in = vec2(880.0, 460.0);
        let mut before = None;
        // A new window, also one limited by another screen than the one now known.
        assert_eq!(chosen_size(&mut before, opens_in, opens_in), None);
        assert_eq!(
            chosen_size(&mut before, opens_in, vec2(1400.0, 800.0)),
            None
        );
        // Resized by hand.
        assert_eq!(
            chosen_size(&mut before, vec2(940.0, 450.0), opens_in),
            Some([940.0, 450.0])
        );
        assert_eq!(
            chosen_size(&mut before, vec2(940.0, 450.0), vec2(880.0, 450.0)),
            None
        );
        // The app put it back to the limited size.
        assert_eq!(chosen_size(&mut before, opens_in, opens_in), None);
    }
}
