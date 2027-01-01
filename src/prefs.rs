//! The settings window: its own window with General, Screenshots, Video and About tabs.
//! Cloud-only options of the original (upload, links, account) are left out on purpose.
//! This file holds its state; what it looks like is in `prefs_view.rs`.

#[path = "prefs_view.rs"]
mod view;

use crate::settings::{
    AfterCapture, ClipFormat, GifQuality, HOTKEY_ACTIONS, Hotkey, ImageFormat, MAX_EXTRA_DIRS,
    Quality, Settings, VIDEO_HOTKEY_ACTIONS, VideoFormat, dir_name, folder_action, short_label,
};
use egui::{Key, Ui, Vec2, ViewportBuilder, ViewportCommand, ViewportId, vec2};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Tab {
    General,
    Screenshots,
    Video,
    About,
}

impl Tab {
    fn name(self) -> &'static str {
        match self {
            Tab::General => "General",
            Tab::Screenshots => "Screenshots",
            Tab::Video => "Video",
            Tab::About => "About",
        }
    }
}

pub struct Prefs {
    pub open: bool,
    pub tab: Tab,
    /// The shortcut being recorded right now.
    pub capturing: Option<String>,
    sized_for: Option<Tab>,
    /// Frames left to ask for the focus. The window is still hidden in its first frame,
    /// and another app may be in front, so it asks again until it has it.
    focus_tries: u8,
    /// The height the last drawn tab's contents have.
    #[cfg(test)]
    body_h: f32,
    /// The desktop can open its own page for changing the shortcuts (Linux).
    pub can_configure_keys: bool,
    /// Frames to wait before the window is made (Linux, see `show`).
    wait: u32,
    /// Check pictures: the height the frame inside the main window loses to its title bar.
    embed_extra: f32,
    /// Linux: the look of the desktop and of the app the title bar was last set for, and the
    /// frames left to send it (see `dress_title_bar`).
    #[cfg(target_os = "linux")]
    title_bar: Option<(bool, egui::Theme)>,
    #[cfg(target_os = "linux")]
    title_bar_sends: u8,
    /// Linux: frames left to tell a new window's title bar its size is fixed.
    #[cfg(target_os = "linux")]
    fix_sends: u8,
    /// macOS: the permissions as last read, and whether the window had the focus then.
    #[cfg(target_os = "macos")]
    perms: Option<(bool, crate::platform::MicStatus)>,
    #[cfg(target_os = "macos")]
    was_focused: bool,
}

#[derive(Default)]
pub struct PrefsOut {
    pub changed: bool,
    pub hotkeys_changed: bool,
    /// Global shortcuts must be paused while a new one is recorded.
    pub capture_started: bool,
    pub capture_ended: bool,
    pub save_dir_changed: bool,
    /// Ask the app to show a folder picker for the save folder.
    pub pick_save_dir: bool,
    /// Ask the app to show a folder picker for the video folder.
    pub pick_video_dir: bool,
    /// Ask the app to show a folder picker for a new extra folder.
    pub pick_extra_dir: bool,
    /// Ask the app to show an app picker for the external editor.
    pub pick_editor_app: bool,
    /// Ask the desktop to show its page for changing the shortcuts (Linux).
    pub configure_keys: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            open: false,
            tab: Tab::General,
            capturing: None,
            sized_for: None,
            focus_tries: 0,
            #[cfg(test)]
            body_h: 0.0,
            can_configure_keys: false,
            wait: 0,
            embed_extra: 0.0,
            #[cfg(target_os = "linux")]
            title_bar: None,
            #[cfg(target_os = "linux")]
            title_bar_sends: 0,
            #[cfg(target_os = "linux")]
            fix_sends: 0,
            #[cfg(target_os = "macos")]
            perms: None,
            #[cfg(target_os = "macos")]
            was_focused: false,
        }
    }
}

/// How many frames (about 30 ms each) the Preferences window keeps itself in front.
const FOCUS_FRAMES: u8 = 20;

impl Prefs {
    pub fn open(&mut self) {
        // Wayland ignores "bring to front" for a window that is already open, so on
        // Linux it is made again (see `show`).
        if cfg!(target_os = "linux") {
            self.wait = if self.open { 1 } else { 30 };
        }
        #[cfg(target_os = "linux")]
        self.new_window();
        self.open = true;
        self.focus_tries = FOCUS_FRAMES;
    }

    pub fn show(&mut self, ctx: &egui::Context, s: &mut Settings) -> PrefsOut {
        let mut out = PrefsOut::default();
        if !self.open {
            return out;
        }
        // Linux: GNOME puts a new window in front only while DyoSnap has the focus. So
        // the window waits until the main window has it (or a moment has passed).
        if self.wait > 0 {
            let main_focused = ctx.input(|i| i.viewport().focused) == Some(true);
            self.wait = if main_focused {
                self.wait.min(1) - 1
            } else {
                self.wait - 1
            };
            ctx.request_repaint_after(std::time::Duration::from_millis(16));
            return out;
        }
        let size = vec2(
            view::WIN_W,
            Self::height(ctx.input(|i| i.viewport().monitor_size)),
        );
        let mut builder = ViewportBuilder::default()
            .with_app_id(crate::platform::APP_ID)
            .with_title(self.title())
            .with_inner_size(size)
            .with_resizable(false)
            .with_minimize_button(false)
            .with_maximize_button(false);
        // The design draws its own header under a see-through title bar.
        if cfg!(target_os = "macos") {
            builder = builder
                .with_fullsize_content_view(true)
                .with_titlebar_shown(false)
                .with_title_shown(false);
        }
        if ctx.embed_viewports() {
            // Check pictures draw the settings inside the main window. Give them the
            // size the real window gets.
            // The frame's own title bar takes `embed_extra` of that height.
            let fixed = vec2(size.x, size.y + self.embed_extra);
            builder = builder
                .with_min_inner_size(fixed)
                .with_max_inner_size(fixed);
        }
        let mut close = false;
        crate::show_immediate(
            ctx,
            ViewportId::from_hash_of("dyosnap_prefs"),
            builder,
            |ui, _| {
                #[cfg(target_os = "linux")]
                {
                    self.dress_title_bar(ui.ctx());
                    self.fix_title_bar_size(ui.ctx());
                    self.hold_size(ui.ctx(), size);
                }
                close = self.draw(ui, s, &mut out);
            },
        );
        if close {
            self.close(&mut out);
        }
        out
    }

    /// One height for all tabs (see `view::WINDOW_H`), less only on a screen too small for
    /// it. Wayland tells no app what the panels leave free, so Linux keeps a wider margin.
    fn height(screen: Option<Vec2>) -> f32 {
        let margin = if cfg!(target_os = "linux") {
            crate::app::SCREEN_MARGIN
        } else {
            40.0
        };
        screen.map_or(view::WINDOW_H, |m| view::WINDOW_H.min(m.y - margin))
    }

    /// Linux: the size of a window that only shows Preferences, on a screen of `screen` points.
    #[cfg(target_os = "linux")]
    pub fn window_size(&self, screen: Vec2) -> Vec2 {
        vec2(view::WIN_W, Self::height(Some(screen)))
    }

    #[cfg(target_os = "linux")]
    pub fn window_title(&self) -> String {
        self.title()
    }

    /// The system's title of the window. It starts with "DyoSnap | ", which other parts
    /// of the app look for.
    fn title(&self) -> String {
        if cfg!(target_os = "macos") {
            "DyoSnap | Settings".to_string()
        } else {
            format!("DyoSnap | {}", self.tab.name())
        }
    }

    /// Linux: no waiting for the main window's focus (see `show`), there is no such window.
    #[cfg(target_os = "linux")]
    pub fn skip_wait(&mut self) {
        self.wait = 0;
    }

    /// Linux: Preferences' own window is about to be made (again).
    #[cfg(target_os = "linux")]
    pub fn new_window(&mut self) {
        self.title_bar = None;
        self.fix_sends = FOCUS_FRAMES;
    }

    /// Linux: the title bar of Preferences' own window follows the desktop, also while the
    /// app's theme is dark for the video window. egui sends a window the app's theme when
    /// that changes, over what was sent here, so this is sent for a few frames after each
    /// change.
    #[cfg(target_os = "linux")]
    fn dress_title_bar(&mut self, ctx: &egui::Context) {
        if ctx.embed_viewports() {
            return;
        }
        let dark = crate::platform::system_is_dark();
        if self.title_bar != Some((dark, ctx.theme())) {
            self.title_bar = Some((dark, ctx.theme()));
            self.title_bar_sends = 3;
        }
        if self.title_bar_sends > 0 {
            self.title_bar_sends -= 1;
            let theme = if dark {
                egui::SystemTheme::Dark
            } else {
                egui::SystemTheme::Light
            };
            ctx.send_viewport_cmd(ViewportCommand::SetTheme(theme));
            ctx.request_repaint();
        }
    }

    /// Linux: states the size of Preferences' own window again while it is new. winit
    /// (0.30) sets the size limits of a window of a fixed size before its own title bar
    /// exists, so on GNOME the title bar took its height from the contents. Set once the
    /// title bar is there, the limits include it. Where the desktop draws the title bar
    /// (KDE), this changes nothing.
    #[cfg(target_os = "linux")]
    fn hold_size(&self, ctx: &egui::Context, size: Vec2) {
        if ctx.embed_viewports() || self.focus_tries == 0 {
            return;
        }
        ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(size));
        ctx.send_viewport_cmd(ViewportCommand::MaxInnerSize(size));
        ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
    }

    /// Linux: tells the title bar winit draws for GNOME that this window has a fixed size,
    /// so a double click on it does not maximize (see the patch in Cargo.toml). winit
    /// makes the bar after the window and does not tell it then, only on a change: hence
    /// there and back. In a new window's first frames, as the bar may not be there in the
    /// first.
    #[cfg(target_os = "linux")]
    pub fn fix_title_bar_size(&mut self, ctx: &egui::Context) {
        if ctx.embed_viewports() || self.fix_sends == 0 {
            return;
        }
        self.fix_sends -= 1;
        ctx.request_repaint();
        ctx.send_viewport_cmd(ViewportCommand::Resizable(true));
        ctx.send_viewport_cmd(ViewportCommand::Resizable(false));
    }

    /// Closes Preferences.
    pub fn close(&mut self, out: &mut PrefsOut) {
        self.open = false;
        self.sized_for = None;
        #[cfg(target_os = "macos")]
        {
            self.perms = None;
        }
        self.cancel_capture(out);
        out.changed = true;
    }

    /// Keeps the window in front for a moment after it opened.
    fn keep_in_front(&mut self, ctx: &egui::Context) {
        // Keep the window in front for a moment: when it was opened from the menu-bar
        // menu, macOS hands the focus back to the app that was in front when the menu
        // closes, which can be a few frames later.
        if self.focus_tries > 0 {
            self.focus_tries -= 1;
            let focused = ctx.input(|i| i.viewport().focused) == Some(true);
            if !focused {
                ctx.send_viewport_cmd(ViewportCommand::Focus);
                // From the second frame on the window exists and can be put in front
                // of other apps' windows too.
                if self.focus_tries < FOCUS_FRAMES - 1 {
                    crate::platform::raise_window("DyoSnap | ");
                }
                if self.focus_tries == 0 {
                    log::info!("preferences: could not take the focus");
                }
            }
            // The frames must go on while the main window is covered by another app.
            ctx.send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::RequestPaintWhileHidden);
            ctx.request_repaint_after(std::time::Duration::from_millis(30));
        }
    }

    /// Everything a frame starts with, whatever the look. Returns true when the window
    /// should close.
    fn begin_frame(&mut self, ctx: &egui::Context) -> bool {
        let mut close = false;
        self.keep_in_front(ctx);
        // Back from System Settings: read the permissions again.
        #[cfg(target_os = "macos")]
        {
            let focused = ctx.input(|i| i.viewport().focused) == Some(true);
            if focused && !self.was_focused {
                self.perms = None;
            }
            self.was_focused = focused;
        }
        if self.sized_for != Some(self.tab) {
            self.sized_for = Some(self.tab);
            ctx.send_viewport_cmd(ViewportCommand::Title(self.title()));
        }
        if ctx.input(|i| i.viewport().close_requested()) {
            close = true;
        }
        if self.capturing.is_none()
            && ctx.input_mut(|i| i.consume_key(egui::Modifiers::COMMAND, Key::W))
        {
            close = true;
        }
        close
    }

    /// Check pictures draw the window inside the main one: learns how much of its height
    /// the frame's own title bar takes.
    fn measure_embedding(&mut self, ctx: &egui::Context, h: f32, height: f32) {
        if ctx.embed_viewports() {
            let extra = h + self.embed_extra - height;
            if (extra - self.embed_extra).abs() > 0.5 {
                self.embed_extra = extra;
                ctx.request_repaint();
            }
        }
    }

    fn cancel_capture(&mut self, out: &mut PrefsOut) {
        if self.capturing.take().is_some() {
            out.capture_ended = true;
        }
    }

    /// Records a new shortcut from the next key press that can be one; Esc cancels.
    fn record_key(&mut self, ui: &mut Ui, s: &mut Settings, out: &mut PrefsOut) {
        let Some(id) = self.capturing.clone() else {
            return;
        };
        // Modifiers are keys of their own and can arrive in the same frame as the key they
        // belong to, so look past every press that is no shortcut. `None` stands for Esc.
        let pressed = ui.input(|i| {
            i.events.iter().find_map(|e| match e {
                egui::Event::Key {
                    key,
                    pressed: true,
                    modifiers: m,
                    ..
                } => {
                    if *key == Key::Escape && !m.any() {
                        return Some(None);
                    }
                    let code = key_to_code(*key)?;
                    let is_fkey = code.starts_with('F')
                        && code.len() > 1
                        && code[1..].chars().all(|c| c.is_ascii_digit());
                    (m.mac_cmd || m.command || m.alt || m.ctrl || is_fkey)
                        .then_some(Some((code, *m)))
                }
                _ => None,
            })
        });
        match pressed {
            Some(None) => self.cancel_capture(out),
            Some(Some((code, m))) => {
                // On Linux `command` is Ctrl; `cmd` stands for it, so `ctrl` stays off.
                let ctrl = m.ctrl && cfg!(target_os = "macos");
                let hk = Hotkey {
                    cmd: m.mac_cmd || m.command,
                    alt: m.alt,
                    ctrl,
                    shift: m.shift,
                    super_key: false,
                    code,
                };
                // One shortcut, one action: across the actions of every tab.
                let others: Vec<String> = screenshot_actions(s)
                    .into_iter()
                    .chain(video_actions())
                    .map(|(i, _)| i)
                    .filter(|i| *i != id && s.hotkey(i).as_ref() == Some(&hk))
                    .collect();
                for o in others {
                    s.keys.insert(o, None);
                }
                s.keys.insert(id.clone(), Some(hk));
                out.changed = true;
                out.hotkeys_changed = true;
                self.cancel_capture(out);
            }
            None => {}
        }
        ui.ctx().request_repaint();
    }
}

/// The actions of the Screenshots tab's shortcuts, as (id, label): the fixed ones, then
/// one "To <folder>" for each extra folder (short, so the folder name fits; the desktop's
/// own list says "Capture area to <folder>").
fn screenshot_actions(s: &Settings) -> Vec<(String, String)> {
    let folders = s.extra_dirs.iter().map(|d| {
        (
            folder_action(d.id),
            format!("To {}", short_label(&dir_name(&d.path))),
        )
    });
    HOTKEY_ACTIONS
        .iter()
        .filter(|(id, _)| *id != "record")
        .map(|(i, l)| (i.to_string(), l.to_string()))
        .chain(folders)
        .collect()
}

/// The full path of the extra folder behind a shortcut id, for the row's hover text.
fn folder_path(s: &Settings, id: &str) -> Option<String> {
    s.extra_dir(id).map(|d| d.path.display().to_string())
}

/// The actions of the Video tab's shortcuts, as (id, label).
fn video_actions() -> Vec<(String, String)> {
    HOTKEY_ACTIONS
        .iter()
        .filter(|(id, _)| *id == "record")
        .chain(VIDEO_HOTKEY_ACTIONS.iter())
        .map(|(i, l)| (i.to_string(), l.to_string()))
        .collect()
}

fn short_path(p: &std::path::Path) -> String {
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

/// Maps a pressed key to a W3C key code ("KeyA", "Digit4", "F5", ...).
pub fn key_to_code(k: Key) -> Option<String> {
    let n = k.name();
    if n.len() == 1 {
        let c = n.chars().next()?;
        if c.is_ascii_alphabetic() {
            return Some(format!("Key{}", c.to_ascii_uppercase()));
        }
        if c.is_ascii_digit() {
            return Some(format!("Digit{c}"));
        }
    }
    if n.starts_with('F') && n.len() > 1 && n[1..].chars().all(|c| c.is_ascii_digit()) {
        return Some(n.to_string());
    }
    Some(
        match k {
            Key::Space => "Space",
            Key::Minus => "Minus",
            Key::Equals | Key::Plus => "Equal",
            Key::Comma => "Comma",
            Key::Period => "Period",
            Key::Slash => "Slash",
            Key::Backslash => "Backslash",
            Key::Semicolon => "Semicolon",
            Key::Quote => "Quote",
            Key::OpenBracket => "BracketLeft",
            Key::CloseBracket => "BracketRight",
            Key::Backtick => "Backquote",
            Key::ArrowUp => "ArrowUp",
            Key::ArrowDown => "ArrowDown",
            Key::ArrowLeft => "ArrowLeft",
            Key::ArrowRight => "ArrowRight",
            Key::Enter => "Enter",
            Key::Tab => "Tab",
            Key::Backspace => "Backspace",
            Key::Delete => "Delete",
            _ => return None,
        }
        .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Cargo drops a patch without failing once the version asked for has moved on.
    #[test]
    fn the_patched_window_frame_is_in_use() {
        let lock = include_str!("../Cargo.lock");
        let entry = lock
            .split("[[package]]")
            .find(|p| p.contains("name = \"sctk-adwaita\""));
        // A crate from a path has no "source" line.
        assert!(entry.is_some_and(|p| !p.contains("source =")));
    }

    /// A new shortcut is being recorded for `id` and `key` is pressed.
    fn press(
        p: &mut Prefs,
        s: &mut Settings,
        id: &str,
        key: Key,
        modifiers: egui::Modifiers,
    ) -> PrefsOut {
        press_in_one_frame(p, s, id, &[(key, modifiers)])
    }

    /// Like `press`, with all the keys arriving in the same frame.
    fn press_in_one_frame(
        p: &mut Prefs,
        s: &mut Settings,
        id: &str,
        keys: &[(Key, egui::Modifiers)],
    ) -> PrefsOut {
        let ctx = egui::Context::default();
        let mut out = PrefsOut::default();
        p.capturing = Some(id.to_string());
        let events = keys
            .iter()
            .map(|&(key, modifiers)| egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            })
            .collect();
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        ctx.run_ui(input, |ui| p.record_key(ui, s, &mut out))
            .drop_without_applying_deltas();
        out
    }

    fn command(code: &str) -> Hotkey {
        Hotkey {
            cmd: true,
            alt: false,
            ctrl: false,
            shift: false,
            super_key: false,
            code: code.to_string(),
        }
    }

    /// Control as the system reports it: on Linux it sets `command` too.
    fn control() -> egui::Modifiers {
        egui::Modifiers {
            ctrl: true,
            command: !cfg!(target_os = "macos"),
            ..Default::default()
        }
    }

    #[test]
    fn modifier_keys_in_the_same_frame_do_not_hide_the_key() {
        let (mut p, mut s) = (Prefs::default(), Settings::default());
        let both = control() | egui::Modifiers::ALT;

        let held = [(Key::ControlLeft, control()), (Key::AltLeft, both)];
        let out = press_in_one_frame(&mut p, &mut s, "area", &held);
        assert!(
            p.capturing.is_some() && !out.changed,
            "modifiers alone keep recording"
        );

        let keys = [held[0], held[1], (Key::Num1, both)];
        let out = press_in_one_frame(&mut p, &mut s, "area", &keys);
        assert!(p.capturing.is_none() && out.changed && out.hotkeys_changed);
        let want = Hotkey {
            cmd: !cfg!(target_os = "macos"),
            alt: true,
            ctrl: cfg!(target_os = "macos"),
            ..command("Digit1")
        };
        assert!(s.hotkey("area") == Some(want));
    }

    #[test]
    fn a_bare_letter_in_the_same_frame_does_not_hide_the_shortcut() {
        let (mut p, mut s) = (Prefs::default(), Settings::default());
        let keys = [
            (Key::J, egui::Modifiers::NONE),
            (Key::K, egui::Modifiers::COMMAND),
        ];
        let out = press_in_one_frame(&mut p, &mut s, "area", &keys);
        assert!(p.capturing.is_none() && out.changed);
        assert!(s.hotkey("area") == Some(command("KeyK")));
    }

    #[test]
    fn a_shortcut_needs_a_modifier_and_esc_cancels() {
        let (mut p, mut s) = (Prefs::default(), Settings::default());
        let before = s.hotkey("area");

        let out = press(&mut p, &mut s, "area", Key::K, egui::Modifiers::NONE);
        assert!(
            p.capturing.is_some() && !out.changed,
            "a bare letter is not taken"
        );

        let out = press(&mut p, &mut s, "area", Key::Escape, egui::Modifiers::NONE);
        assert!(p.capturing.is_none() && out.capture_ended && !out.changed);
        assert!(s.hotkey("area") == before);

        let out = press(&mut p, &mut s, "area", Key::K, egui::Modifiers::COMMAND);
        assert!(p.capturing.is_none() && out.capture_ended && out.changed && out.hotkeys_changed);
        assert!(s.hotkey("area") == Some(command("KeyK")));
    }

    #[test]
    fn a_shortcut_leaves_the_action_that_had_it() {
        let (mut p, mut s) = (Prefs::default(), Settings::default());
        press(&mut p, &mut s, "area", Key::K, egui::Modifiers::COMMAND);
        // An action of the other tab takes the same keys.
        press(&mut p, &mut s, "record", Key::K, egui::Modifiers::COMMAND);
        assert!(s.hotkey("record") == Some(command("KeyK")));
        assert!(s.hotkey("area").is_none());
    }
}
