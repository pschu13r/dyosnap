//! Opening files and apps, notifications, launch at login, and where logs go.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

/// Opens a file or folder with its default app.
pub fn open_path(path: &Path) {
    let _ = Command::new("xdg-open").arg(path).spawn();
}

/// The `file://` URI of a path: bytes other than letters, digits, `-._~` and `/` are
/// written as %XX, so "%", "#", "?" and spaces in a name stay part of the name.
fn file_uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut uri = String::from("file://");
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~' | b'/') {
            uri.push(b as char);
        } else {
            uri.push_str(&format!("%{b:02X}"));
        }
    }
    uri
}

/// Shows a file in the file manager, selected.
pub fn reveal_path(path: &Path) {
    let uri = file_uri(path);
    let shown = pollster::block_on(async {
        let c = zbus::Connection::session().await?;
        c.call_method(
            Some("org.freedesktop.FileManager1"),
            "/org/freedesktop/FileManager1",
            Some("org.freedesktop.FileManager1"),
            "ShowItems",
            &(vec![uri.as_str()], ""),
        )
        .await
    })
    .is_ok();
    if !shown && let Some(dir) = path.parent() {
        open_path(dir);
    }
}

/// Opens a file in a given app: a .desktop file, a command name such as "gimp", or
/// empty for the default app.
pub fn open_with(app: &str, path: &Path) {
    if app.trim().is_empty() {
        open_path(path);
    } else if app.ends_with(".desktop") {
        let _ = Command::new("gio").arg("launch").arg(app).arg(path).spawn();
    } else {
        let _ = Command::new(app).arg(path).spawn();
    }
}

/// macOS only: there the Preferences window has to be put in front by hand. On Wayland
/// the desktop decides, and `Prefs::open` makes the window again instead.
pub fn raise_window(_title: &str) {}

/// The connection notifications are sent on. GNOME closes a notification as soon as its
/// sender leaves the bus, so it stays open.
static NOTIFY: OnceLock<zbus::Connection> = OnceLock::new();

/// Whether the desktop holds popups back right now. GNOME and other notification
/// services do not have the property: they never do here.
async fn inhibited(c: &zbus::Connection) -> bool {
    c.call_method(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        Some("org.freedesktop.DBus.Properties"),
        "Get",
        &("org.freedesktop.Notifications", "Inhibited"),
    )
    .await
    .and_then(|r| r.body().deserialize::<zbus::zvariant::OwnedValue>())
    .is_ok_and(|v| bool::try_from(v).unwrap_or(false))
}

/// Shows a desktop notification.
pub fn notify(title: &str, body: &str) {
    let (title, body) = (title.to_string(), body.to_string());
    std::thread::spawn(move || {
        let _ = pollster::block_on(async {
            let c = match NOTIFY.get() {
                Some(c) => c,
                None => {
                    let new = zbus::Connection::session().await?;
                    NOTIFY.get_or_init(|| new)
                }
            };
            // "Saved" comes while the selection overlay is still open, and KDE holds popups
            // back for a fullscreen window. Wait for it to close, but send in any case.
            let start = Instant::now();
            while start.elapsed() < Duration::from_secs(1) && inhibited(c).await {
                std::thread::sleep(Duration::from_millis(10));
            }
            let hints: HashMap<&str, zbus::zvariant::Value> = HashMap::new();
            c.call_method(
                Some("org.freedesktop.Notifications"),
                "/org/freedesktop/Notifications",
                Some("org.freedesktop.Notifications"),
                "Notify",
                &(
                    "DyoSnap",
                    0u32,
                    super::APP_ID,
                    title.as_str(),
                    body.as_str(),
                    Vec::<&str>::new(),
                    hints,
                    4000i32,
                ),
            )
            .await
        });
    });
}

// Words for the interface.
pub const THIS_COMPUTER: &str = "this computer";
pub const FILE_MANAGER: &str = "Files";
pub const VIDEO_PLAYER: &str = "Video Player";
pub const SCREEN_PERMISSION_HINT: &str =
    "Allow DyoSnap to take screenshots when your desktop asks.";
pub const FFMPEG_HINT: &str = "install ffmpeg with your package manager";
/// Image editors offered in the settings: (value stored in the settings, label).
pub const EDITOR_APPS: &[(&str, &str)] = &[("", "Default App")];
pub const DEFAULT_EDITOR: &str = "";
/// Where "Choose…" starts, and the file type it accepts.
pub const EDITOR_DIR: &str = "/usr/share/applications";
pub const EDITOR_EXT: &str = "desktop";

/// The name of an image editor as stored in the settings: empty for the default app,
/// a .desktop file, or a command.
pub fn editor_label(app: &str) -> String {
    if app.trim().is_empty() {
        return "Default App".into();
    }
    if app.ends_with(".desktop")
        && let Ok(text) = std::fs::read_to_string(app)
        && let Some(n) = text.lines().find_map(|l| l.strip_prefix("Name="))
    {
        return n.trim().to_string();
    }
    Path::new(app)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(app)
        .to_string()
}

/// Runs once at start. Makes sure the desktop knows DyoSnap: a .desktop file with
/// DyoSnap's app id gives it its name and icon, and the portals need it to remember
/// what was allowed. A package (.deb, .rpm) or AppImage tool that installed one wins, and
/// DyoSnap's own copy in ~/.local/share goes; otherwise that copy is kept pointing at
/// this binary.
pub fn prepare() {
    refresh_login_item();
    std::thread::spawn(|| {
        super::recording::h264_encoder();
    });
    let name = format!("{}.desktop", super::APP_ID);
    let user_dir = dirs::data_dir();
    let system_dirs =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    let installed_elsewhere = system_dirs
        .split(':')
        .filter(|d| !d.is_empty())
        .any(|d| Path::new(d).join("applications").join(&name).is_file());
    let Some(data) = user_dir else { return };
    if installed_elsewhere {
        // A copy from an earlier tarball start would hide the package's entry and start
        // the old binary from the app list.
        let _ = std::fs::remove_file(data.join("applications").join(&name));
        let _ = std::fs::remove_file(
            data.join("icons/hicolor/256x256/apps")
                .join(format!("{}.png", super::APP_ID)),
        );
        return;
    }
    let exe = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok());
    let Some(exe) = exe else { return };
    let entry = include_str!("../../../linux/io.github.pschu13r.DyoSnap.desktop").replace(
        "Exec=dyosnap",
        &format!("Exec={}", desktop_quote(&exe.display().to_string())),
    );
    let path = data.join("applications").join(&name);
    if std::fs::read_to_string(&path).ok().as_deref() != Some(entry.as_str()) {
        let _ = std::fs::create_dir_all(data.join("applications"));
        let _ = std::fs::write(&path, entry);
    }
    let icon = data
        .join("icons/hicolor/256x256/apps")
        .join(format!("{}.png", super::APP_ID));
    if !icon.is_file() {
        let _ = std::fs::create_dir_all(icon.parent().unwrap_or(Path::new(".")));
        let _ = std::fs::write(
            &icon,
            include_bytes!("../../../linux/io.github.pschu13r.DyoSnap.png"),
        );
    }
}

/// Quotes a path for the Exec line of a .desktop file.
fn desktop_quote(s: &str) -> String {
    if s.chars()
        .all(|c| c.is_ascii_alphanumeric() || "/._-+".contains(c))
    {
        return s.to_string();
    }
    let mut q = String::from("\"");
    for c in s.chars() {
        if matches!(c, '"' | '`' | '$' | '\\') {
            q.push('\\');
        }
        if c == '%' {
            q.push('%');
        }
        q.push(c);
    }
    q.push('"');
    q
}

/// Nothing to set up on Linux.
pub fn event_loop_hook(_quiet: bool) -> eframe::EventLoopBuilderHook {
    Box::new(|_| {})
}

/// Bold fonts for text annotations, first one found wins.
pub const ANNOTATION_FONTS: &[&str] = &[
    "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/dejavu-sans-fonts/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
    "/usr/share/fonts/liberation-sans/LiberationSans-Bold.ttf",
];

/// Font with arrow and key symbols, used as a fallback in the interface.
pub const SYMBOL_FONT: &str = "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf";

/// Where the crash log goes: ~/.local/state/dyosnap.
pub fn log_dir() -> Option<PathBuf> {
    dirs::state_dir()
        .or_else(|| dirs::home_dir().map(|h| h.join(".local/state")))
        .map(|d| d.join("dyosnap"))
}

// ---------------------------------------------------------------- launch at login
// A .desktop file in ~/.config/autostart, the freedesktop way. Started at login, the
// app opens in the tray only.

fn autostart_path() -> Option<PathBuf> {
    dirs::config_dir().map(|d| {
        d.join("autostart")
            .join(format!("{}.desktop", super::APP_ID))
    })
}

/// Points "Launch at login" at this binary. After a switch from the tarball to a package
/// the entry still starts the old tarball binary otherwise.
fn refresh_login_item() {
    let Some(path) = autostart_path() else { return };
    let Ok(text) = std::fs::read_to_string(&path) else {
        return;
    };
    let exe = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok());
    let Some(exe) = exe else { return };
    let want = format!(
        "Exec={} --background",
        desktop_quote(&exe.display().to_string())
    );
    if !text.lines().any(|l| l == want) {
        set_login_item(true);
    }
}

pub fn login_item_enabled() -> bool {
    autostart_path().is_some_and(|p| p.is_file())
}

/// Linux: a login start passes `--background` (see `set_login_item`).
pub fn launched_at_login() -> bool {
    false
}

pub fn set_login_item(on: bool) {
    let Some(path) = autostart_path() else { return };
    if !on {
        let _ = std::fs::remove_file(&path);
        return;
    }
    // Inside an AppImage the binary lives in a temporary mount; start the AppImage itself.
    let exe = std::env::var_os("APPIMAGE")
        .map(PathBuf::from)
        .or_else(|| std::env::current_exe().ok());
    let Some(exe) = exe else { return };
    let exe = desktop_quote(&exe.display().to_string());
    let body = format!(
        "[Desktop Entry]\nType=Application\nName=DyoSnap\nExec={exe} --background\nIcon={id}\nX-GNOME-Autostart-enabled=true\nNoDisplay=true\n",
        id = super::APP_ID
    );
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(&path, body);
}

/// Plays the desktop's camera shutter sound, as `screencapture` does on macOS. The sound
/// comes from the installed sound themes (freedesktop's is on GNOME and KDE); it plays
/// through PipeWire or PulseAudio. Nothing happens when neither is there.
pub fn play_capture_sound() {
    let mut dirs: Vec<std::path::PathBuf> = dirs::data_dir().into_iter().collect();
    let sys =
        std::env::var("XDG_DATA_DIRS").unwrap_or_else(|_| "/usr/local/share:/usr/share".into());
    dirs.extend(std::env::split_paths(&sys));
    let file = dirs
        .iter()
        .flat_map(|d| {
            ["freedesktop", "ocean", "oxygen", "Yaru"]
                .map(|t| d.join("sounds").join(t).join("stereo"))
        })
        .flat_map(|d| ["oga", "ogg", "wav"].map(|e| d.join(format!("camera-shutter.{e}"))))
        .find(|p| p.is_file());
    let Some(file) = file else { return };
    std::thread::spawn(move || {
        for player in ["/usr/bin/pw-play", "/usr/bin/paplay"] {
            if let Ok(mut child) = std::process::Command::new(player)
                .arg(&file)
                .stdout(std::process::Stdio::null())
                .stderr(std::process::Stdio::null())
                .spawn()
            {
                let _ = child.wait();
                return;
            }
        }
    });
}

// The permission settings exist on macOS only. Shared code names this but never calls it.
pub fn open_privacy(_pane: crate::platform::Pane) {}

#[cfg(test)]
mod tests {
    use super::file_uri;
    use std::path::Path;

    #[test]
    fn file_uris_are_percent_encoded() {
        assert_eq!(
            file_uri(Path::new("/home/a/Shot.png")),
            "file:///home/a/Shot.png"
        );
        assert_eq!(
            file_uri(Path::new("/home/a/My 100%#1?.png")),
            "file:///home/a/My%20100%25%231%3F.png"
        );
        assert_eq!(file_uri(Path::new("/h/Bär.png")), "file:///h/B%C3%A4r.png");
    }
}
