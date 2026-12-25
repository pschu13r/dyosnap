//! The About tab of the settings window: version, what DyoSnap is, links to the project and the licenses.
//! DyoSnap makes no network connections itself; every link opens in the browser.
//! The tab is drawn in `prefs_view.rs`; its links are here.

use std::path::{Path, PathBuf};

const REPO: &str = "https://github.com/pschu13r/dyosnap";

pub fn website() {
    open_url(REPO);
}

pub fn updates() {
    open_url(&format!("{REPO}/releases"));
}

pub fn report_problem() {
    open_url(&format!("{REPO}/issues"));
}

/// Opens the licenses of the software DyoSnap ships with.
pub fn licenses() {
    match notices_file() {
        Some(p) => crate::platform::open_path(&p),
        None => open_url(&format!("{REPO}/blob/main/THIRD_PARTY_NOTICES.txt")),
    }
}

fn open_url(url: &str) {
    crate::platform::open_path(Path::new(url));
}

/// THIRD_PARTY_NOTICES.txt of this copy: in the app bundle (macOS), next to the program
/// (Linux package), or at the top of the source folder (run from source).
fn notices_file() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let dir = exe.parent()?;
    [
        dir.join("../Resources"),
        dir.to_path_buf(),
        dir.join("../.."),
    ]
    .into_iter()
    .map(|d| d.join("THIRD_PARTY_NOTICES.txt"))
    .find(|p| p.is_file())
}
