//! GNOME shows a tray icon only with the AppIndicator extension. When the tray has no host,
//! this finds out why (the extension is off, needs a login, is broken or is missing) and
//! fixes the first two when the person clicks. All of it blocks, so call it from a thread.

use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use zbus::zvariant::OwnedValue;

/// Extension ids: Fedora, Arch and upstream, and Ubuntu.
const UUIDS: [&str; 2] = [
    "appindicatorsupport@rgcjonas.gmail.com",
    "ubuntu-appindicators@ubuntu.com",
];
const SCHEMA: &str = "org.gnome.shell";
const KEY: &str = "enabled-extensions";

/// What keeps the tray icon away, and what the hint offers for it.
#[derive(Clone, Debug, PartialEq)]
pub enum Case {
    /// Installed and known to the shell, but turned off.
    Off(String),
    /// Installed after login: the shell loads it after the next login.
    LoginNeeded(String),
    /// Listed to load at the next login. Waiting for the person to log out.
    LogOut,
    /// The person chose to log out later.
    LoginLater,
    /// The shell reports an error, or the extension does not support this GNOME version.
    Broken,
    /// Not installed.
    Missing,
}

/// What `GetExtensionInfo` says about one extension.
#[derive(Debug, PartialEq)]
enum Info {
    /// The shell does not know it (empty answer).
    Unknown,
    Off,
    Broken,
    /// Enabled and not broken: not the reason for a missing tray host.
    Other,
}

/// Whether this is a GNOME session (also "ubuntu:GNOME").
pub fn is_gnome() -> bool {
    std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.to_uppercase().contains("GNOME"))
}

/// `state` and `enabled` of the info dict, `None` when the key is missing.
/// State values: 1 active, 2 inactive, 3 error, 4 out of date, others while loading.
fn classify(state: Option<f64>, enabled: Option<bool>) -> Info {
    if state.is_none() && enabled.is_none() {
        return Info::Unknown;
    }
    match state {
        Some(s) if s == 3.0 || s == 4.0 => Info::Broken,
        _ if enabled == Some(false) => Info::Off,
        _ => Info::Other,
    }
}

/// Picks the case from what is known per extension: (info, folder exists).
fn decide(found: &[(Info, bool)]) -> Option<Case> {
    let pick = |f: &dyn Fn(&(Info, bool)) -> bool| found.iter().position(f);
    if let Some(i) = pick(&|(i, _)| *i == Info::Off) {
        return Some(Case::Off(UUIDS[i].into()));
    }
    if pick(&|(i, _)| *i == Info::Broken).is_some() {
        return Some(Case::Broken);
    }
    if let Some(i) = pick(&|(i, dir)| *i == Info::Unknown && *dir) {
        return Some(Case::LoginNeeded(UUIDS[i].into()));
    }
    // Active and still no tray host: not a case we can explain, so keep the generic hint.
    if pick(&|(i, _)| *i == Info::Other).is_some() {
        return None;
    }
    Some(Case::Missing)
}

fn data_dirs() -> Vec<PathBuf> {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut v = vec![match std::env::var("XDG_DATA_HOME") {
        Ok(d) if !d.is_empty() => PathBuf::from(d),
        _ => PathBuf::from(home).join(".local/share"),
    }];
    let sys = match std::env::var("XDG_DATA_DIRS") {
        Ok(d) if !d.is_empty() => d,
        _ => "/usr/local/share:/usr/share".into(),
    };
    v.extend(sys.split(':').filter(|s| !s.is_empty()).map(PathBuf::from));
    v
}

fn installed(uuid: &str) -> bool {
    data_dirs()
        .iter()
        .any(|d| d.join("gnome-shell/extensions").join(uuid).is_dir())
}

const SHELL_EXT: (&str, &str, &str) = (
    "org.gnome.Shell.Extensions",
    "/org/gnome/Shell/Extensions",
    "org.gnome.Shell.Extensions",
);

fn info_of(uuid: &str) -> zbus::Result<Info> {
    pollster::block_on(async {
        let c = zbus::Connection::session().await?;
        let reply = c
            .call_method(
                Some(SHELL_EXT.0),
                SHELL_EXT.1,
                Some(SHELL_EXT.2),
                "GetExtensionInfo",
                &(uuid,),
            )
            .await?;
        let info: HashMap<String, OwnedValue> = reply.body().deserialize()?;
        let state = info.get("state").and_then(|v| f64::try_from(v).ok());
        let enabled = info.get("enabled").and_then(|v| bool::try_from(v).ok());
        Ok(classify(state, enabled))
    })
}

/// Finds out why the tray has no host. `None` when it can not tell (not GNOME, or the
/// shell does not answer): the generic hint stays.
pub fn detect() -> Option<Case> {
    if !is_gnome() {
        return None;
    }
    let mut found = Vec::new();
    for uuid in UUIDS {
        match info_of(uuid) {
            Ok(i) => found.push((i, installed(uuid))),
            Err(e) => {
                log::info!(target: "dyosnap", "tray: GNOME extension info failed: {e}");
                return None;
            }
        }
    }
    let case = decide(&found);
    match &case {
        Some(Case::Off(u)) => {
            log::info!(target: "dyosnap", "tray: GNOME extension {u} is installed but off")
        }
        Some(Case::LoginNeeded(u)) => {
            log::info!(target: "dyosnap", "tray: GNOME extension {u} is installed but loads only after a new login")
        }
        Some(Case::Broken) => {
            log::info!(target: "dyosnap", "tray: GNOME extension is installed but broken")
        }
        Some(Case::Missing) => {
            log::info!(target: "dyosnap", "tray: GNOME extension is not installed")
        }
        _ => log::info!(target: "dyosnap", "tray: GNOME extension looks fine, no tray host anyway"),
    }
    case
}

/// Turns the extension on now. The shell answers false for one it has not loaded.
pub fn enable(uuid: &str) -> Result<(), String> {
    let ok: bool = pollster::block_on(async {
        let c = zbus::Connection::session().await?;
        let reply = c
            .call_method(
                Some(SHELL_EXT.0),
                SHELL_EXT.1,
                Some(SHELL_EXT.2),
                "EnableExtension",
                &(uuid,),
            )
            .await?;
        reply.body().deserialize::<bool>()
    })
    .map_err(|e| e.to_string())?;
    if ok {
        Ok(())
    } else {
        Err("GNOME could not turn it on.".into())
    }
}

/// Adds the extension to the list GNOME loads at login. Keeps every other entry.
pub fn enable_at_login(uuid: &str) -> Result<(), String> {
    let get = Command::new("gsettings")
        .args(["get", SCHEMA, KEY])
        .output()
        .map_err(|e| e.to_string())?;
    if !get.status.success() {
        return Err("Could not read the list of extensions.".into());
    }
    let Some(new) = append_uuid(&String::from_utf8_lossy(&get.stdout), uuid) else {
        return Ok(());
    };
    let set = Command::new("gsettings")
        .args(["set", SCHEMA, KEY, &new])
        .status()
        .map_err(|e| e.to_string())?;
    if set.success() {
        Ok(())
    } else {
        Err("Could not change the list of extensions.".into())
    }
}

/// Asks GNOME to log out. GNOME asks the person to confirm.
pub fn logout() -> Result<(), String> {
    pollster::block_on(async {
        let c = zbus::Connection::session().await?;
        c.call_method(
            Some("org.gnome.SessionManager"),
            "/org/gnome/SessionManager",
            Some("org.gnome.SessionManager"),
            "Logout",
            &(0u32,),
        )
        .await
        .map(|_| ())
    })
    .map_err(|e| e.to_string())
}

/// `gsettings get` prints "['a', 'b']", or "@as []" for an empty list. Returns the list with
/// `uuid` added, or `None` when it is in there already.
fn append_uuid(list: &str, uuid: &str) -> Option<String> {
    let t = list.trim();
    let t = t.strip_prefix("@as").unwrap_or(t).trim();
    let inner = t
        .strip_prefix('[')
        .and_then(|t| t.strip_suffix(']'))
        .unwrap_or("")
        .trim();
    if inner.contains(&format!("'{uuid}'")) || inner.contains(&format!("\"{uuid}\"")) {
        return None;
    }
    Some(if inner.is_empty() {
        format!("['{uuid}']")
    } else {
        format!("[{inner}, '{uuid}']")
    })
}

/// The command that installs the extension, from the text of /etc/os-release.
/// `None` for a distro we do not know.
fn install_command(os_release: &str) -> Option<&'static str> {
    let mut ids = Vec::new();
    for line in os_release.lines() {
        if let Some(v) = line
            .strip_prefix("ID=")
            .or_else(|| line.strip_prefix("ID_LIKE="))
        {
            ids.extend(v.trim_matches('"').split_whitespace().map(str::to_string));
        }
    }
    if ids.iter().any(|i| i == "fedora") {
        Some("sudo dnf install gnome-shell-extension-appindicator")
    } else if ids.iter().any(|i| i == "debian" || i == "ubuntu") {
        Some("sudo apt install gnome-shell-extension-appindicator")
    } else {
        None
    }
}

/// The install command for this system, if we know it.
pub fn install_hint() -> Option<&'static str> {
    install_command(&std::fs::read_to_string("/etc/os-release").unwrap_or_default())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_to_list() {
        assert_eq!(
            append_uuid("['a@b', 'c@d']\n", "x@y").unwrap(),
            "['a@b', 'c@d', 'x@y']"
        );
        assert_eq!(append_uuid("['a@b']", "x@y").unwrap(), "['a@b', 'x@y']");
    }

    #[test]
    fn appends_to_empty_list() {
        assert_eq!(append_uuid("@as []\n", "x@y").unwrap(), "['x@y']");
        assert_eq!(append_uuid("[]", "x@y").unwrap(), "['x@y']");
    }

    #[test]
    fn keeps_present_entry() {
        assert_eq!(append_uuid("['a@b', 'x@y']", "x@y"), None);
    }

    #[test]
    fn maps_info() {
        assert_eq!(classify(None, None), Info::Unknown);
        assert_eq!(classify(Some(2.0), Some(false)), Info::Off);
        assert_eq!(classify(Some(1.0), Some(true)), Info::Other);
        assert_eq!(classify(Some(3.0), Some(true)), Info::Broken);
        assert_eq!(classify(Some(4.0), Some(false)), Info::Broken);
    }

    #[test]
    fn decides_case() {
        let u = UUIDS;
        assert_eq!(
            decide(&[(Info::Off, true), (Info::Unknown, false)]),
            Some(Case::Off(u[0].into()))
        );
        assert_eq!(
            decide(&[(Info::Unknown, false), (Info::Off, true)]),
            Some(Case::Off(u[1].into()))
        );
        assert_eq!(
            decide(&[(Info::Unknown, true), (Info::Unknown, false)]),
            Some(Case::LoginNeeded(u[0].into()))
        );
        assert_eq!(
            decide(&[(Info::Broken, true), (Info::Unknown, false)]),
            Some(Case::Broken)
        );
        assert_eq!(
            decide(&[(Info::Unknown, false), (Info::Unknown, false)]),
            Some(Case::Missing)
        );
        assert_eq!(decide(&[(Info::Other, true), (Info::Unknown, false)]), None);
    }

    #[test]
    fn picks_install_command() {
        assert!(
            install_command("NAME=Fedora\nID=fedora\n")
                .unwrap()
                .contains("dnf")
        );
        assert!(
            install_command("ID=pop\nID_LIKE=\"ubuntu debian\"\n")
                .unwrap()
                .contains("apt")
        );
        assert_eq!(install_command("ID=arch\n"), None);
    }
}
