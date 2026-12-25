//! Linux only: the window comes and goes (no tray host, Wayland), so the state outlives it.

use super::*;

use crate::platform::gnome_ext::{self, Case};

/// What the hint on the home view shows for a GNOME without the tray extension.
pub(super) struct ExtHint {
    pub case: Case,
    /// A click is being handled on a thread.
    pub busy: bool,
    pub error: Option<String>,
}

/// The text and buttons of the hint, for the start page to draw.
#[derive(Default)]
pub(super) struct TrayHint {
    pub text: String,
    /// The command that installs the extension.
    pub command: Option<String>,
    pub error: Option<String>,
    /// Label, what a click does, and whether it is the main one.
    pub buttons: Vec<(&'static str, ExtClick, bool)>,
    pub busy: bool,
}

/// Which step a thread did, and how it went.
pub(super) enum ExtEvent {
    Detected(Option<Case>),
    Enabled(Result<(), String>),
    LoginSet(Result<(), String>),
    LoggedOut(Result<(), String>),
}

/// A click on the hint.
pub(super) enum ExtClick {
    TurnOn,
    LogOut,
    Later,
    Copy(String),
}

impl DyoSnap {
    /// Linux: asks GNOME why there is no tray host. Runs on a thread: D-Bus blocks.
    pub(super) fn detect_ext(&mut self, ctx: &egui::Context) {
        if !gnome_ext::is_gnome() {
            return;
        }
        self.ext_thread(ctx, || ExtEvent::Detected(gnome_ext::detect()));
    }

    fn ext_thread(&self, ctx: &egui::Context, work: impl FnOnce() -> ExtEvent + Send + 'static) {
        let (tx, ctx) = (self._tx.clone(), ctx.clone());
        std::thread::spawn(move || {
            let _ = tx.send(AppEvent::Ext(work()));
            crate::wake(&ctx);
        });
    }

    /// Linux: the person clicked a button of the hint.
    pub(super) fn ext_click(&mut self, ctx: &egui::Context, click: ExtClick) {
        let Some(hint) = &mut self.ext else { return };
        match (click, hint.case.clone()) {
            (ExtClick::TurnOn, Case::Off(uuid)) => {
                hint.busy = true;
                hint.error = None;
                self.ext_thread(ctx, move || ExtEvent::Enabled(gnome_ext::enable(&uuid)));
            }
            (ExtClick::TurnOn, Case::LoginNeeded(uuid)) => {
                hint.busy = true;
                hint.error = None;
                self.ext_thread(ctx, move || {
                    ExtEvent::LoginSet(gnome_ext::enable_at_login(&uuid))
                });
            }
            (ExtClick::LogOut, Case::LogOut) => {
                hint.busy = true;
                hint.error = None;
                self.ext_thread(ctx, || ExtEvent::LoggedOut(gnome_ext::logout()));
            }
            (ExtClick::Later, Case::LogOut) => hint.case = Case::LoginLater,
            (ExtClick::Copy(cmd), _) => {
                platform::copy_text(&cmd);
                self.toast("Copied the command", None);
            }
            _ => {}
        }
    }

    /// Linux: what the start page's card says about a desktop without a tray host.
    pub(super) fn tray_hint(&self) -> TrayHint {
        const NAME: &str = "\"AppIndicator and KStatusNotifierItem Support\"";
        let mut out = TrayHint::default();
        let Some(hint) = &self.ext else {
            out.text = format!(
                "Your desktop shows none. On GNOME, install and turn on the extension {NAME}. The icon \
                 then appears by itself. A new install may need a new login first. Your shortcuts work \
                 without it."
            );
            return out;
        };
        let note = "Your shortcuts work without the icon.";
        out.busy = hint.busy;
        out.error = hint.error.clone();
        out.text = match &hint.case {
            Case::Off(_) => {
                out.buttons.push(("Turn on", ExtClick::TurnOn, true));
                format!(
                    "The tray icon needs the GNOME extension {NAME}. It is installed. Turn it on to see the tray icon."
                )
            }
            Case::LoginNeeded(_) => {
                out.buttons.push(("Turn on", ExtClick::TurnOn, true));
                format!(
                    "The tray icon needs the GNOME extension {NAME}. It is installed. Turn it on and log in \
                     again to see the tray icon."
                )
            }
            Case::LogOut => {
                out.buttons.push(("Log out now", ExtClick::LogOut, true));
                out.buttons.push(("Later", ExtClick::Later, false));
                "The extension is turned on. Log in again to load it.".into()
            }
            Case::LoginLater => {
                "The extension is turned on. The tray icon appears after your next login.".into()
            }
            Case::Broken => format!(
                "The GNOME extension {NAME} is installed, but GNOME reports an error or the extension does \
                 not support this GNOME version. {note}"
            ),
            Case::Missing => {
                let text =
                    format!("The tray icon needs the GNOME extension {NAME}. It is not installed.");
                match gnome_ext::install_hint() {
                    Some(cmd) => {
                        out.command = Some(cmd.to_string());
                        out.buttons
                            .push(("Copy", ExtClick::Copy(cmd.to_string()), false));
                        text
                    }
                    None => format!("{text} Install it with your package manager."),
                }
            }
        };
        out
    }

    /// Linux: a thread of the hint is done.
    pub(super) fn ext_event(&mut self, ev: ExtEvent) {
        if let ExtEvent::Detected(case) = ev {
            self.ext = case.map(|case| ExtHint {
                case,
                busy: false,
                error: None,
            });
            return;
        }
        let Some(hint) = &mut self.ext else { return };
        hint.busy = false;
        match ev {
            // The icon follows by itself (`tray-online` clears the hint).
            ExtEvent::Enabled(Ok(())) | ExtEvent::LoggedOut(Ok(())) => hint.busy = true,
            ExtEvent::LoginSet(Ok(())) => hint.case = Case::LogOut,
            ExtEvent::Enabled(Err(e))
            | ExtEvent::LoginSet(Err(e))
            | ExtEvent::LoggedOut(Err(e)) => {
                log::warn!(target: "dyosnap", "tray: GNOME extension step failed: {e}");
                hint.error = Some(e);
            }
            ExtEvent::Detected(_) => {}
        }
    }

    /// Linux: there is no tray host (see `no_tray`).
    #[cfg(target_os = "linux")]
    pub fn no_tray(&self) -> bool {
        self.no_tray
    }

    /// Linux: whether the window has to be open (it is shown, or the record area is being chosen).
    #[cfg(target_os = "linux")]
    pub fn wants_window(&self) -> bool {
        self.visible || self.select.is_some() || self.prefs.open
    }

    /// Linux: the window is wanted only for Preferences (opened from the tray, no picture,
    /// video or record area). Then the window itself shows Preferences, with no second one.
    #[cfg(target_os = "linux")]
    pub fn prefs_only(&self) -> bool {
        self.prefs.open && !self.visible && self.select.is_none()
    }

    /// Linux: called right before the window is made. In Preferences-only mode it returns
    /// the size and title the window gets.
    #[cfg(target_os = "linux")]
    pub fn window_opening(&mut self) -> Option<(Vec2, String)> {
        self.root_prefs = self.prefs_only();
        self.root_closing = false;
        self.remake = false;
        if self.root_prefs {
            // There is no main window whose focus there is to wait for.
            self.prefs.skip_wait();
            Some((
                self.prefs.window_size(self.monitor),
                self.prefs.window_title(),
            ))
        } else {
            None
        }
    }

    /// Linux: the frame of a window that shows Preferences only. Returns true when the
    /// frame is done (the caller draws nothing else).
    #[cfg(target_os = "linux")]
    pub(super) fn prefs_only_frame(&mut self, ui: &mut Ui) -> bool {
        if !self.root_prefs {
            return false;
        }
        let ctx = ui.ctx().clone();
        if !self.prefs_only() {
            // Something needs the real main window (a picture, a video, the record area).
            // Close this one; main.rs makes it again in the main size, and Preferences
            // then goes on as its own window.
            if !self.root_closing {
                self.root_closing = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
            return true;
        }
        self.prefs.skip_wait();
        self.prefs.fix_title_bar_size(&ctx);
        // This frame ends early, before the one that sets the theme (see `frame`).
        ctx.set_theme(self.window_theme());
        self.prefs.can_configure_keys = self.hotkeys.as_ref().is_some_and(|h| h.can_configure());
        let mut out = crate::prefs::PrefsOut::default();
        let mut close = false;
        egui::CentralPanel::no_frame().show(ui, |ui| {
            close = self.prefs.draw(ui, &mut self.settings, &mut out);
        });
        if close {
            // Close the window too (for Ctrl+W; a close request is closing it already).
            self.prefs.close(&mut out);
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }
        self.handle_prefs_out(&ctx, out);
        true
    }

    /// The size the window opens in: the one a just opened picture or video asks for, or the
    /// last one. On Linux the window is made anew each time it shows, and Wayland ignores a
    /// resize sent before the window is on screen, so the size has to be right from the start.
    /// Never larger than the screen has room for.
    #[cfg(target_os = "linux")]
    pub fn open_size(&self) -> Vec2 {
        self.pending_size
            .unwrap_or_else(|| self.window_size())
            .min(self.usable_screen())
    }

    /// Linux: the largest window content the screen has room for. Wayland tells no app what
    /// the panels leave free, so a margin is taken off the screen's size.
    #[cfg(target_os = "linux")]
    pub fn usable_screen(&self) -> Vec2 {
        self.monitor - Vec2::splat(SCREEN_MARGIN)
    }

    /// Linux: the record area is being chosen; the window opens full screen for it.
    #[cfg(target_os = "linux")]
    pub fn selecting(&self) -> bool {
        self.select.is_some()
    }

    /// Linux: the work of a frame while no window is open: tray and shortcut events,
    /// finished captures, the recording timer.
    #[cfg(target_os = "linux")]
    pub fn tick_hidden(&mut self, ctx: &egui::Context) {
        self.handle_events(ctx);
        self.test_open_prefs(ctx);
    }

    /// Linux: the window was opened again with a new graphics context, so every picture
    /// and letter has to be sent to the graphics card again.
    #[cfg(target_os = "linux")]
    pub fn reattach(&mut self, ctx: &egui::Context) {
        // egui sends a window the theme only when it changes, and this window is new.
        let theme = self.window_theme();
        ctx.set_theme(theme);
        ctx.send_viewport_cmd(ViewportCommand::SetTheme(match theme {
            egui::Theme::Light => egui::SystemTheme::Light,
            egui::Theme::Dark => egui::SystemTheme::Dark,
        }));
        // A new window's first size is not one somebody chose.
        self.start_size = None;
        // Preferences' own window is new too.
        self.prefs.new_window();
        self.checker = None;
        // The start page's pictures and thumbnails.
        self.home_ui.forget();
        self.recent_dirty = true;
        if let Some(ed) = &mut self.ed {
            ed.forget_texture();
        }
        if let Some(v) = &mut self.video {
            v.forget_textures();
            let pos = v.pos;
            v.seek(ctx, pos);
        }
        if let Some(sel) = &mut self.select {
            for scr in &mut sel.screens {
                scr.tex = None;
            }
        }
        // See resend_lost_uploads: this always rebuilds the font texture.
        ctx.set_glyph_rasterizers(Vec::new());
        widgets::forget_icons(ctx);
    }

    /// Linux: the area is chosen in the main window, full screen, plus one more full-screen
    /// window per other screen (see `select_overlay`). The compositor opens the main window
    /// where the mouse or focus is; Wayland tells no app where the mouse is, but the window
    /// learns its screen. Show that screen's frozen picture there. If that screen was not
    /// shared, move the window to the first shared one. Once per selection. After that no
    /// window moves: the screen with the pointer is the one that is gray.
    #[cfg(target_os = "linux")]
    pub(super) fn place_selection(&mut self, frame: &eframe::Frame) {
        let Some(sel) = &mut self.select else { return };
        let Some(win) = frame.winit_window() else {
            return;
        };
        if sel.placed {
            return;
        }
        // Until the window is on a screen, the compositor has not chosen one yet.
        let Some(current) = win.current_monitor() else {
            return;
        };
        sel.placed = true;
        // The winit monitor of every screen, for the extra windows (see `select_overlay`).
        let monitors: Vec<_> = win.available_monitors().collect();
        sel.monitor_idx = sel
            .screens
            .iter()
            .map(|s| {
                monitors.iter().position(|m| {
                    m.name()
                        .and_then(|n| platform::output_bounds(&n))
                        .is_some_and(|b| b.min == s.bounds.min)
                })
            })
            .collect();
        let here = current.name().and_then(|n| platform::output_bounds(&n));
        if let Some(i) = here.and_then(|b| sel.screens.iter().position(|s| s.bounds.min == b.min)) {
            log::info!(target: "dyosnap", "selection on {:?} (screen {i})", current.name());
            sel.shown = i;
            if !sel.shot && !sel.touched && sel.hover_screen.is_none() {
                // The record area starts on this screen too (until a pointer event says
                // that the pointer is on another one).
                let b = sel.screens[i].bounds;
                sel.rect = Some(Rect::from_center_size(b.center(), b.size() * 0.75));
            }
            return;
        }
        let Some(first) = sel.screens.first() else {
            return;
        };
        Self::move_window(win, first.bounds.min);
    }

    /// Linux: puts the full-screen window on the screen whose top-left is `at`. KWin keeps a
    /// window that is already full screen where it is: leave full screen first, then ask for
    /// it on the other screen. Only used once, when the window opened on a screen that was
    /// not shared.
    #[cfg(target_os = "linux")]
    fn move_window(win: &winit::window::Window, at: Pos2) {
        let Some(target) = platform::output_name_at(at) else {
            return;
        };
        let Some(m) = win
            .available_monitors()
            .find(|m| m.name().as_deref() == Some(target.as_str()))
        else {
            return;
        };
        log::info!(target: "dyosnap", "selection moves to {target}");
        win.set_fullscreen(None);
        win.set_fullscreen(Some(winit::window::Fullscreen::Borderless(Some(m))));
    }
}

/// Linux: the app as eframe sees it while a window is open. The state outlives the
/// window (see `run_linux` in main.rs).
#[cfg(target_os = "linux")]
pub struct Shared(pub std::rc::Rc<std::cell::RefCell<DyoSnap>>);

#[cfg(target_os = "linux")]
impl eframe::App for Shared {
    fn logic(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        self.0.borrow_mut().logic(ctx, frame);
    }
    fn ui(&mut self, ui: &mut Ui, frame: &mut eframe::Frame) {
        self.0.borrow_mut().ui(ui, frame);
    }
    fn clear_color(&self, visuals: &egui::Visuals) -> [f32; 4] {
        self.0.borrow().clear_color(visuals)
    }
    // No on_exit: closing the window only hides DyoSnap. Quit saves and exits by itself.
}
