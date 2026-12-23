//! Shared helpers for talking to the xdg-desktop-portal, and the desktop's light or dark.

use ashpd::desktop::settings::{ColorScheme, Settings};
use futures_util::StreamExt;
use std::sync::Once;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::mpsc;
use std::time::Duration;

/// Whether the desktop asks for dark windows. Dark until the portal says otherwise.
static DARK: AtomicBool = AtomicBool::new(true);

/// What was chosen in Settings instead of the desktop's look: 1 light, 2 dark, 0 neither.
static CHOSEN: AtomicU8 = AtomicU8::new(0);

/// Whether DyoSnap's light windows are to be dark: as chosen in Settings, else as the
/// desktop asks.
pub fn system_is_dark() -> bool {
    match CHOSEN.load(Ordering::Relaxed) {
        1 => false,
        2 => true,
        _ => DARK.load(Ordering::Relaxed),
    }
}

/// Takes the choice made in Settings; None follows the desktop.
pub fn set_appearance(dark: Option<bool>) {
    let chosen = match dark {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    };
    CHOSEN.store(chosen, Ordering::Relaxed);
}

/// Takes what the portal says; true if that changed the look. "No preference" is light, as
/// for other apps: GNOME reports it for its light style.
fn take(scheme: ColorScheme) -> bool {
    let dark = matches!(scheme, ColorScheme::PreferDark);
    DARK.swap(dark, Ordering::Relaxed) != dark
}

/// Reads light or dark from the settings portal and keeps it current, calling `changed`
/// after every change: winit tells nothing about it on Wayland. Waits a moment for the
/// first answer, so the first window opens in the right colours. Without an answer the
/// windows stay dark.
pub fn watch_appearance(changed: impl Fn() + Send + 'static) {
    let (first, answered) = mpsc::channel();
    std::thread::spawn(move || {
        register();
        let result: ashpd::Result<()> = pollster::block_on(async {
            let settings = Settings::new().await?;
            // Listen before asking, so no change falls between the two.
            let mut changes = std::pin::pin!(settings.receive_color_scheme_changed().await?);
            if take(settings.color_scheme().await?) {
                changed();
            }
            let _ = first.send(());
            while let Some(scheme) = changes.next().await {
                if take(scheme) {
                    changed();
                }
            }
            Ok(())
        });
        if let Err(e) = result {
            log::info!(target: "dyosnap", "portal: light or dark is unknown: {e}");
        }
    });
    let _ = answered.recv_timeout(Duration::from_millis(500));
}

/// Tells the portal which app is asking, so it can remember what was allowed. Only
/// needed outside Flatpak; harmless when it fails (older portals).
pub fn register() {
    static ONCE: Once = Once::new();
    ONCE.call_once(|| {
        if let Ok(id) = ashpd::AppID::try_from(super::APP_ID)
            && let Err(e) = pollster::block_on(ashpd::register_host_app(id))
        {
            log::info!(target: "dyosnap", "portal: could not register app id: {e}");
        }
    });
}
