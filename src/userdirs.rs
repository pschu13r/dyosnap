//! The user's folders (home, config, cache, Pictures ...) where macOS and the freedesktop
//! specs (XDG base directories, user-dirs.dirs) put them. Only what DyoSnap asks for.

use std::path::PathBuf;

/// $HOME, else the home folder from the user database (what `std` does).
pub fn home_dir() -> Option<PathBuf> {
    std::env::home_dir()
}

#[cfg(target_os = "macos")]
fn library(sub: &str) -> Option<PathBuf> {
    home_dir().map(|h| h.join("Library").join(sub))
}

/// An XDG base directory: the variable if it holds an absolute path (the spec says to
/// ignore anything else), else `~/<default>`.
#[cfg(not(target_os = "macos"))]
fn xdg(var: &str, default: &str) -> Option<PathBuf> {
    xdg_from(std::env::var_os(var), home_dir(), default)
}

#[cfg(not(target_os = "macos"))]
fn xdg_from(
    value: Option<std::ffi::OsString>,
    home: Option<PathBuf>,
    default: &str,
) -> Option<PathBuf> {
    value
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| home.map(|h| h.join(default)))
}

pub fn config_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    return library("Application Support");
    #[cfg(not(target_os = "macos"))]
    xdg("XDG_CONFIG_HOME", ".config")
}

pub fn cache_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    return library("Caches");
    #[cfg(not(target_os = "macos"))]
    xdg("XDG_CACHE_HOME", ".cache")
}

/// $XDG_DATA_HOME or ~/.local/share.
#[cfg(not(target_os = "macos"))]
pub fn data_dir() -> Option<PathBuf> {
    xdg("XDG_DATA_HOME", ".local/share")
}

/// $XDG_STATE_HOME or ~/.local/state.
#[cfg(not(target_os = "macos"))]
pub fn state_dir() -> Option<PathBuf> {
    xdg("XDG_STATE_HOME", ".local/state")
}

/// $XDG_RUNTIME_DIR, if it holds an absolute path.
#[cfg(not(target_os = "macos"))]
pub fn runtime_dir() -> Option<PathBuf> {
    std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
}

pub fn picture_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    return home_dir().map(|h| h.join("Pictures"));
    #[cfg(not(target_os = "macos"))]
    user_dir("PICTURES")
}

pub fn video_dir() -> Option<PathBuf> {
    #[cfg(target_os = "macos")]
    return home_dir().map(|h| h.join("Movies"));
    #[cfg(not(target_os = "macos"))]
    user_dir("VIDEOS")
}

/// A folder from `user-dirs.dirs` (in the XDG config folder), None if it does not name it.
#[cfg(not(target_os = "macos"))]
fn user_dir(name: &str) -> Option<PathBuf> {
    let home = home_dir()?;
    let bytes = std::fs::read(config_dir()?.join("user-dirs.dirs")).ok()?;
    parse_user_dir(&home, name, &bytes)
}

/// Finds `XDG_<name>_DIR="..."` in the text of user-dirs.dirs, which xdg-user-dirs-update
/// writes: a double-quoted shell string, either `$HOME/<path>` or an absolute path. Other
/// lines are skipped. `$HOME/` alone means the folder is switched off.
#[cfg(any(not(target_os = "macos"), test))]
fn parse_user_dir(home: &std::path::Path, name: &str, bytes: &[u8]) -> Option<PathBuf> {
    use std::ffi::OsString;
    use std::os::unix::ffi::OsStringExt;

    let key = format!("XDG_{name}_DIR");
    for line in bytes.split(|b| *b == b'\n') {
        let Some(eq) = line.iter().position(|b| *b == b'=') else {
            continue;
        };
        let (k, v) = (trim_blank(&line[..eq]), trim_blank(&line[eq + 1..]));
        if k != key.as_bytes() || v.len() < 2 || v[0] != b'"' || v[v.len() - 1] != b'"' {
            continue;
        }
        let v = &v[1..v.len() - 1];
        let (relative, v) = if v == b"$HOME/" {
            continue;
        } else if let Some(rest) = v.strip_prefix(b"$HOME/") {
            (true, rest)
        } else if v.starts_with(b"/") {
            (false, v)
        } else {
            continue;
        };
        let value = OsString::from_vec(unescape(v));
        return Some(if relative {
            home.join(value)
        } else {
            PathBuf::from(value)
        });
    }
    None
}

/// Undoes the backslashes of a shell double-quoted string.
#[cfg(any(not(target_os = "macos"), test))]
fn unescape(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut it = s.iter().copied();
    while let Some(b) = it.next() {
        if b == b'\\' {
            out.extend(it.next());
        } else {
            out.push(b);
        }
    }
    out
}

/// Without the spaces and tabs at both ends.
#[cfg(any(not(target_os = "macos"), test))]
fn trim_blank(s: &[u8]) -> &[u8] {
    let blank = |b: &&u8| **b == b' ' || **b == b'\t';
    let start = s.iter().take_while(blank).count();
    let s = &s[start..];
    &s[..s.len() - s.iter().rev().take_while(blank).count()]
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn pick(home: &str, name: &str, text: &str) -> Option<PathBuf> {
        parse_user_dir(Path::new(home), name, text.as_bytes())
    }

    #[test]
    fn user_dirs_file() {
        let text = "# comment\nXDG_DESKTOP_DIR=\"$HOME/Desktop\"\n XDG_PICTURES_DIR = \"$HOME/Bilder\" \nXDG_VIDEOS_DIR=\"/mnt/videos\"\n";
        assert_eq!(
            pick("/home/a", "PICTURES", text),
            Some("/home/a/Bilder".into())
        );
        assert_eq!(pick("/home/a", "VIDEOS", text), Some("/mnt/videos".into()));
        assert_eq!(pick("/home/a", "MUSIC", text), None);
        assert_eq!(pick("/home/a", "PICTURES", ""), None);
    }

    #[test]
    fn user_dirs_rejects_what_the_spec_does() {
        // Relative, unquoted, switched off ("$HOME/"), bare "$HOME", wrong prefix.
        for v in [
            "\"Bilder\"",
            "/x",
            "\"$HOME/\"",
            "\"$HOME\"",
            "\"$HOxyzME/Videos\"",
            "\"\"",
            "\"",
        ] {
            assert_eq!(
                pick("/home/a", "PICTURES", &format!("XDG_PICTURES_DIR={v}")),
                None,
                "{v}"
            );
        }
    }

    #[test]
    fn user_dirs_first_valid_line_wins_and_unescapes() {
        let text = "XDG_PICTURES_DIR=\"bad\"\nXDG_PICTURES_DIR=\"$HOME/a\\$b \\\\c\"\nXDG_PICTURES_DIR=\"/later\"\n";
        assert_eq!(
            pick("/home/a", "PICTURES", text),
            Some("/home/a/a$b \\c".into())
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn xdg_ignores_relative_values() {
        let home = Some(PathBuf::from("/home/a"));
        let var = |v: &str| Some(std::ffi::OsString::from(v));
        assert_eq!(
            xdg_from(var("/cfg"), home.clone(), ".config"),
            Some("/cfg".into())
        );
        assert_eq!(
            xdg_from(var("cfg"), home.clone(), ".config"),
            Some("/home/a/.config".into())
        );
        assert_eq!(
            xdg_from(var(""), home.clone(), ".config"),
            Some("/home/a/.config".into())
        );
        assert_eq!(
            xdg_from(None, home, ".config"),
            Some("/home/a/.config".into())
        );
        assert_eq!(xdg_from(None, None, ".config"), None);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn macos_folders_sit_under_home() {
        let h = home_dir().unwrap();
        assert_eq!(config_dir(), Some(h.join("Library/Application Support")));
        assert_eq!(cache_dir(), Some(h.join("Library/Caches")));
        assert_eq!(picture_dir(), Some(h.join("Pictures")));
        assert_eq!(video_dir(), Some(h.join("Movies")));
    }
}
