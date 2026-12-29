//! The per-frame loop: `logic` and `ui` of the eframe app.

use super::window::chosen_size;
use super::*;

impl eframe::App for DyoSnap {
    // macOS: not in `logic`, which sees no new events while the window is hidden or covered.
    #[cfg(target_os = "macos")]
    fn raw_input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        if input.events.contains(&egui::Event::WindowFocused(true)) {
            self.ask_focus = None;
        }
    }

    fn logic(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(target_os = "linux")]
        {
            self.place_selection(_frame);
            if let Some(w) = _frame.winit_window() {
                platform::attach_clipboard(w);
                let focused = ctx.input(|i| i.viewport().focused) == Some(true);
                // Not on a window that is about to be made again: the new one needs it.
                if !self.remake && std::mem::take(&mut self.raise) && !focused {
                    platform::activate(w);
                }
            }
            if let Some(t) = self.clipboard_wait {
                if platform::clipboard_ready_known() || t.elapsed() > Duration::from_millis(1500) {
                    self.clipboard_wait = None;
                    self.open_clipboard(ctx);
                } else {
                    ctx.request_repaint_after(Duration::from_millis(20));
                }
            }
        }
        #[cfg(target_os = "macos")]
        if let Some(w) = _frame.winit_window() {
            crate::remember_root_window(w);
        }
        // Remember the screen size while the main window is around.
        if let Some(m) = ctx.input(|i| i.viewport().monitor_size)
            && m.x > 100.0
        {
            self.monitor = m;
        }
        if let Some(p) = ctx.input(|i| i.viewport().native_pixels_per_point) {
            self.native_ppp = p;
        }

        // The window can get shown by macOS itself; keep the flag honest.
        // Not on Linux: there the window is closed to hide it, and it still reports focus
        // in its last frames, which would open it again (for example while recording).
        if cfg!(target_os = "macos") && ctx.input(|i| i.viewport().focused) == Some(true) {
            self.visible = true;
        }

        // macOS: the focus was refused (see `show_window`): ask once more, when DyoSnap has got
        // an event newer than the window. Once, and at once: egui's `Focus` command waits for
        // the frame to be painted, and could reach macOS after the person switched away.
        // `raw_input_hook` ends this if DyoSnap has had the focus meanwhile.
        #[cfg(target_os = "macos")]
        if let Some(shown) = self.ask_focus.take()
            && !platform::app_active()
            && platform::uptime() - shown < 2.0
        {
            if platform::got_event_since(shown)
                && let Some(w) = _frame.winit_window()
            {
                w.focus_window();
            } else {
                self.ask_focus = Some(shown);
                ctx.request_repaint_after(Duration::from_millis(10));
            }
        }
        #[cfg(not(target_os = "linux"))]
        self.poll_pending_rec(ctx);
        self.resend_lost_uploads(ctx);
        // Before the events: one of them may ask for it, and it is for the next frame.
        #[cfg(target_os = "macos")]
        if std::mem::take(&mut self.show_after_paint) {
            self.show_window(ctx);
        }
        self.handle_events(ctx);
        self.reset_cursor_after_capture(ctx);
        if test_env("LS_TEST_AUTOREC") {
            if let Some(r) = &self.recording
                && r.rec.elapsed() > Duration::from_secs(3)
            {
                eprintln!("TEST rect={:?} screen={:?}", r.rect, r.screen);
                self.run_action(ctx, Action::FinishRec);
            }
            if let Some(v) = &self.video
                && !self.test_dialog_done
            {
                self.test_dialog_done = true;
                eprintln!("TEST video={}", v.path.display());
            }
        }
        if test_env("LS_TEST_RECORD") && !self.test_prefs_done {
            self.test_prefs_done = true;
            self.run_action(ctx, Action::Record);
        }

        if test_env("LS_TEST_EDIT")
            && !self.test_dialog_done
            && let Some(ed) = &mut self.ed
        {
            self.test_dialog_done = true;
            let font = self.font.clone();
            ed.apply_resize(&font, 300, 200);
        }
        self.auto_copy_edits(ctx);
        self.test_open_prefs(ctx);

        // Closing the window keeps DyoSnap in the menu bar. On Linux the window really
        // closes (Wayland can't hide it) and main.rs keeps the app running.
        // (A window that shows only Preferences handles its close request itself.)
        #[cfg(target_os = "linux")]
        let prefs_root = self.root_prefs;
        #[cfg(not(target_os = "linux"))]
        let prefs_root = false;
        // Without a tray host the window is put away too: the shortcuts still work.
        #[cfg(target_os = "linux")]
        let can_hide = self.tray.is_some() || self.no_tray;
        #[cfg(not(target_os = "linux"))]
        let can_hide = self.tray.is_some();
        // `remake` closes the window too, but the picture stays.
        if ctx.input(|i| i.viewport().close_requested()) && can_hide && !prefs_root && !self.remake
        {
            #[cfg(not(target_os = "linux"))]
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.close_document(ctx);
            self.hide_window(ctx);
        }
        #[cfg(target_os = "macos")]
        {
            // An export that just finished has closed its video: the window goes before it
            // could take the start page's size and look.
            self.put_away_closed(ctx);
            self.sync_editor_window(_frame);
        }

        // Linux: nothing wants the window any more (see `hide_window`): close it. Not in the
        // frame that ended a selection, but in the next one: the extra windows of the selection
        // are dropped at the end of that frame. If the main window is dropped in the same pass
        // of winit's event loop in which one of them is removed, eframe quits the loop before
        // winit has removed the main window, and it stays on the screen as it was. Which
        // window winit handles first is random.
        #[cfg(target_os = "linux")]
        if self.remake || (!self.visible && self.select.is_none() && !self.root_prefs) {
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        if let Some(t) = &self.toast {
            let now = Instant::now();
            if now >= t.until {
                self.toast = None;
            } else {
                ctx.request_repaint_after(t.until - now);
            }
        }

        if let Some(s) = &mut self.shot {
            s.frames += 1;
            if s.frames >= 120 && !s.sent {
                s.sent = true;
                let path = s.path.clone();
                ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::ScreenshotCallback::new(
                    move |img| {
                        let [w, h] = img.resolution();
                        let mut raw = Vec::with_capacity(w * h * 4);
                        for p in img.pixels() {
                            raw.extend_from_slice(&p.to_srgba_unmultiplied());
                        }
                        if let Some(buf) = image::RgbaImage::from_raw(w as u32, h as u32, raw) {
                            if let Some(d) = path.parent() {
                                let _ = std::fs::create_dir_all(d);
                            }
                            let _ = buf.save(&path);
                        }
                        std::process::exit(0);
                    },
                )));
            }
            ctx.request_repaint();
        }
        #[cfg(target_os = "macos")]
        self.watch_clipboard(ctx);
    }

    fn ui(&mut self, ui: &mut Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        #[cfg(target_os = "linux")]
        if self.prefs_only_frame(ui) {
            return;
        }
        // Debug builds: LS_CAPTURE_DEMO draws the capture views in this window.
        #[cfg(all(debug_assertions, target_os = "macos"))]
        if capture::mac::demo(self, ui) {
            return;
        }
        // Take ⌘W before anything is drawn: on Linux COMMAND is Ctrl, and an active text box
        // would see Ctrl+W first and delete the last word before the editor closes.
        let close_key = ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::W));
        if self.checker.is_none() {
            let a = Color32::from_gray(44);
            let b = Color32::from_gray(52);
            let img = ColorImage::new([2, 2], vec![a, b, b, a]);
            self.checker = Some(ctx.load_texture("checker", img, TextureOptions::NEAREST_REPEAT));
        }
        // With `remake` the size is for the next window.
        if !self.remake
            && let Some(sz) = self.pending_size.take()
        {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(sz));
        }
        // Linux: note the size of the normal window, so it opens again in that size. The
        // editor and video windows size themselves and do not change the start page's size.
        // Not in the last frames of a window that is on its way out: after a Save the document
        // is closed already, but the window still has its size (see `put_away_closed`).
        if cfg!(target_os = "linux")
            && self.select.is_none()
            && self.visible
            && !self.remake
            && !self.close_after_save
        {
            // Wayland gives no window position, so `inner_rect` is empty there; the size of
            // the window's area is known all the same.
            let (r, full, min, max) = ctx.input(|i| {
                let v = i.viewport();
                (i.viewport_rect(), v.fullscreen, v.minimized, v.maximized)
            });
            if full != Some(true) && min != Some(true) {
                let size = vec2(r.width().round(), r.height().round());
                if size.x >= 100.0 {
                    if self.has_document() {
                        self.document_size = Some(size);
                        self.start_size = None;
                    } else if max != Some(true) {
                        // As `open_size` limits it.
                        let opens_in = self
                            .window_size()
                            .min(self.monitor - Vec2::splat(SCREEN_MARGIN));
                        if let Some(chosen) = chosen_size(&mut self.start_size, size, opens_in) {
                            self.settings.window_size = Some(chosen);
                        }
                    }
                }
            }
        }
        if let Some(p) = self.pending_pos.take() {
            ctx.send_viewport_cmd(ViewportCommand::OuterPosition(p));
        }

        // Pictures dropped onto the window open in the editor.
        let dropped: Vec<PathBuf> = ctx.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .filter(|p| !p.as_os_str().is_empty())
                .collect()
        });
        if let Some(p) = dropped.first() {
            self.open_file(&ctx, p);
        }

        let mut action = None;

        // Area selection before a recording.
        let selecting_in_root = cfg!(target_os = "linux") && self.select.is_some();
        let mut sel_out = self.select_overlay(
            &ctx,
            if selecting_in_root {
                Some(&mut *ui)
            } else {
                None
            },
        );
        if test_env("LS_TEST_AUTOREC")
            && self.select.as_ref().is_some_and(|s| s.countdown.is_none())
        {
            let t = *self.test_select_since.get_or_insert_with(Instant::now);
            if t.elapsed() > Duration::from_millis(1500) {
                if let Some(r) = self.select.as_ref().and_then(|s| s.rect) {
                    sel_out = SelectOut::Record(r);
                }
            } else {
                ctx.request_repaint_after(Duration::from_millis(100));
            }
        }
        // Linux: the screens are shared again for this recording: now as if Record was just
        // clicked.
        #[cfg(target_os = "linux")]
        if let Some(s) = &mut self.select
            && s.reshare == Some(capture::Reshare::Done)
            && !matches!(sel_out, SelectOut::Cancel)
            && let Some(r) = s.rect
        {
            s.reshare = None;
            sel_out = SelectOut::Record(r);
        }
        // Linux: before the countdown and the recording, the share may have to be started again.
        #[cfg(target_os = "linux")]
        if let SelectOut::Record(r) = sel_out
            && self.reshare_for(&ctx, r)
        {
            sel_out = SelectOut::None;
        }
        // Linux: without a red frame during the recording (GNOME), a countdown shows the area first.
        #[cfg(target_os = "linux")]
        let framed = platform::frame_supported();
        #[cfg(not(target_os = "linux"))]
        let framed = true;
        match sel_out {
            SelectOut::None => {}
            SelectOut::Shot(r) => {
                let sel = self.select.take();
                self.drop_late_pictures();
                platform::end_screen_session();
                let target = sel.as_ref().and_then(|s| s.target.clone());
                // A full-screen capture is not an area to repeat with "Capture Previous Area".
                let chosen = !sel
                    .as_ref()
                    .is_some_and(|s| matches!(s.instant, Some((_, None))));
                let path = sel
                    .as_ref()
                    .and_then(|s| capture::crop_screens(&s.screens, r));
                // `screencapture` plays its own sound for the captures it takes itself.
                if path.is_some() && self.settings.sound {
                    platform::play_capture_sound();
                }
                self.visible = false;
                match path {
                    Some(p) => {
                        if chosen {
                            self.last_area = Some(r);
                            platform::set_last_area(r);
                        }
                        self.handle_capture(&ctx, p, target, Some(r));
                    }
                    None => {
                        self.show_window(&ctx);
                        self.toast("Could not read the screen.", None);
                    }
                }
                if selecting_in_root {
                    if self.visible {
                        // The editor (or the window that was open) takes over the main window.
                        ctx.send_viewport_cmd(ViewportCommand::Fullscreen(false));
                        ctx.send_viewport_cmd(ViewportCommand::Decorations(true));
                        #[cfg(target_os = "linux")]
                        let size = self.open_size();
                        #[cfg(not(target_os = "linux"))]
                        let size = self.window_size();
                        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
                    } else {
                        // Copy only: the selection window just goes away.
                        self.visible = true;
                        self.hide_window(&ctx);
                    }
                }
            }
            SelectOut::Cancel => {
                self.select = None;
                // macOS: Esc before the picture was there; it is not wanted any more.
                if let Some(job) = self.job.take() {
                    job.cancelled
                        .store(true, std::sync::atomic::Ordering::SeqCst);
                }
                platform::end_screen_session();
                if selecting_in_root {
                    // A cancelled capture leaves no window: the selection window just goes away.
                    self.visible = true;
                    self.hide_window(&ctx);
                }
            }
            SelectOut::Record(r)
                if selecting_in_root
                    && !framed
                    && self.select.as_ref().is_some_and(|s| s.countdown.is_none()) =>
            {
                // Show the area a moment with a countdown, then record.
                if let Some(s) = &mut self.select {
                    s.rect = Some(r);
                    s.drag = None;
                    s.settings_open = false;
                    s.countdown = Some(Instant::now());
                }
                ctx.request_repaint();
            }
            SelectOut::Record(r) => {
                let (screen, bounds, scale) = self
                    .select
                    .as_ref()
                    .and_then(|s| {
                        let list: Vec<platform::Display> = s
                            .screens
                            .iter()
                            .map(|x| platform::Display {
                                bounds: x.bounds,
                                scale: x.scale,
                            })
                            .collect();
                        if list.is_empty() {
                            return None;
                        }
                        let i = platform::display_index_at(&list, r.center());
                        // The recorder counts screens as `displays()` does; the overlay may hold
                        // them in another order (macOS: the screen under the mouse first).
                        let screen = platform::displays()
                            .iter()
                            .position(|d| d.bounds.min == list[i].bounds.min)
                            .unwrap_or(i);
                        Some((screen, list[i].bounds, list[i].scale))
                    })
                    .unwrap_or((
                        0,
                        Rect::from_min_size(Pos2::ZERO, self.monitor),
                        self.native_ppp,
                    ));
                self.select = None;
                self.drop_late_pictures();
                // macOS: the selection windows are dropped at the end of this frame. The recorder
                // starts a few frames later, when they are off the screen (`poll_pending_rec`).
                #[cfg(not(target_os = "linux"))]
                {
                    self.pending_rec = Some(capture::PendingRec {
                        rect: r,
                        screen,
                        bounds,
                        scale,
                        since: Instant::now(),
                        frames: 0,
                    });
                    ctx.request_repaint();
                }
                #[cfg(target_os = "linux")]
                self.start_recording(&ctx, r, screen, bounds, scale);
                if selecting_in_root {
                    if self.recording.is_some() {
                        // The main window was the selection; it goes away for the recording.
                        self.visible = true;
                        self.hide_window(&ctx);
                    } else {
                        self.leave_full_screen(&ctx);
                    }
                }
            }
        }
        if selecting_in_root {
            // The main window shows only the selection this frame.
            return;
        }
        // Linux: frame and control bar are layer surfaces (see platform::RecFrame); GNOME
        // has neither, there the recording is controlled from the tray and the shortcuts.
        if !cfg!(target_os = "linux")
            && let Some(a) = self.recording_overlays(&ctx)
        {
            action = Some(a);
        }

        // Settings, in a window of their own.
        self.prefs.can_configure_keys = self.hotkeys.as_ref().is_some_and(|h| h.can_configure());
        let out = self.prefs.show(&ctx, &mut self.settings);
        self.handle_prefs_out(&ctx, out);

        let editor = self.ed.is_some();
        let video = self.video.is_some();
        // egui tells the window when this changes, which restyles the title bar GNOME's
        // windows get from winit.
        #[cfg(target_os = "linux")]
        ctx.set_theme(self.window_theme());
        let mut title_double_click = false;
        if editor {
            let look = self.begin_editor_style(ui, widgets::system_dark(&ctx));
            egui::CentralPanel::no_frame().show(ui, |ui| {
                let out = self.editor_view(ui, look);
                action = out.action.or(action);
                title_double_click = out.title_double_click;
            });
        } else if video {
            // Dark whatever the system says.
            let look = widgets::begin_style(ui, true);
            egui::CentralPanel::no_frame().show(ui, |ui| {
                let out = self.video_window(ui, &look);
                action = out.action.or(action);
                title_double_click = out.title_double_click;
            });
            widgets::end_style(&ctx);
        } else {
            // The start page. Not into a window that has just been put away: a second
            // safeguard behind `take_off_screen`.
            #[cfg(target_os = "macos")]
            let put_away = std::mem::take(&mut self.put_away);
            #[cfg(not(target_os = "macos"))]
            let put_away = false;
            if !put_away {
                egui::CentralPanel::no_frame().show(ui, |ui| action = self.home(ui).or(action));
            }
        }

        self.permission_prompt(&ctx);

        // ⌘, (Linux: Ctrl+,) opens Settings with the window in front, as the menus say.
        if self.settings.settings_key().is_some()
            && ctx.input_mut(|i| i.consume_key(Modifiers::COMMAND, Key::Comma))
        {
            action = Some(Action::Settings);
        }

        // ⌘W closes the picture editor (or video) and puts the window away, like ⌘W in other Mac apps.
        if close_key {
            self.close_document(&ctx);
            self.close_after_save = true;
        }
        self.editor_shortcuts(&ctx);
        self.put_away_closed(&ctx);
        self.resize_window(&ctx);

        if let Some(a) = action {
            self.run_action(&ctx, a);
        }
        if editor {
            self.end_editor_style(&ctx);
        }
        // The selection ended (or never ran): eframe closes its windows after this frame.
        #[cfg(target_os = "macos")]
        if self.select.is_none() {
            capture::dismiss_overlays();
        }
        // Again after this frame's changes, so the window has its shape before it shows.
        #[cfg(target_os = "macos")]
        {
            self.watch_clipboard(&ctx);
            self.sync_editor_window(_frame);
            if title_double_click && let Some(w) = &self.mac_window {
                platform::title_bar_double_click(w);
            }
        }
        #[cfg(not(target_os = "macos"))]
        let _ = title_double_click;
    }

    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.prepare_quit();
    }
}
