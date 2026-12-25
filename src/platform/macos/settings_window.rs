//! What the settings window needs from AppKit: light or dark, and the window
//! buttons placed where the design has them, in the header that lies under the title bar.

use super::editor_window::dress;
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSWindow, NSWindowButton, NSWindowStyleMask};
use objc2_foundation::{NSPoint, NSRect, NSSize};

/// The title bar's height: the buttons sit in its middle, 27 points below the top.
const TITLE_H: f64 = 54.0;
/// Left edge of the close button, and the step to the next one.
const BUTTON_X: f64 = 20.0;
const BUTTON_STEP: f64 = 23.0;

/// Call every frame for the window with exactly this title; does nothing until it exists,
/// and nothing when all is in place already.
pub fn dress_settings_window(title: &str) {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    for window in NSApplication::sharedApplication(mtm).windows().iter() {
        if window.title().to_string() != title {
            continue;
        }
        // egui makes its windows dark.
        dress(&window);
        // AppKit puts the buttons back when it lays out the title bar.
        place_buttons(&window);
    }
}

fn place_buttons(window: &NSWindow) {
    if window.styleMask().contains(NSWindowStyleMask::FullScreen) {
        return;
    }
    let Some(close) = window.standardWindowButton(NSWindowButton::CloseButton) else {
        return;
    };
    // SAFETY: the title bar view and its container stay as long as the window.
    let Some(container) = (unsafe { close.superview().and_then(|v| v.superview()) }) else {
        return;
    };
    let frame = window.frame();
    let want = NSRect::new(
        NSPoint::new(0.0, frame.size.height - TITLE_H),
        NSSize::new(frame.size.width, TITLE_H),
    );
    if container.frame() != want {
        container.setFrame(want);
    }
    let kinds = [
        NSWindowButton::CloseButton,
        NSWindowButton::MiniaturizeButton,
        NSWindowButton::ZoomButton,
    ];
    for (i, kind) in kinds.into_iter().enumerate() {
        let Some(button) = window.standardWindowButton(kind) else {
            continue;
        };
        let at = NSPoint::new(
            BUTTON_X + i as f64 * BUTTON_STEP,
            (TITLE_H - button.frame().size.height) / 2.0,
        );
        if button.frame().origin != at {
            button.setFrameOrigin(at);
        }
    }
}
