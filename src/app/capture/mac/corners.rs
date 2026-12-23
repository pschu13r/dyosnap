//! Round corners for the window of the recording bar.

use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2::msg_send;

/// Rounds the corners of the windows with exactly this title. What DyoSnap draws into is opaque
/// (as its main window is), so a see-through window would have black corners: instead the layer
/// that holds the drawing is cut to the shape. Only a window not rounded yet is changed, so it
/// can run every frame.
pub(super) fn round_window(title: &str, radius: f64) {
    let (Some(cls), Some(color)) = (AnyClass::get(c"NSApplication"), AnyClass::get(c"NSColor")) else { return };
    unsafe {
        let Some(app): Option<Retained<AnyObject>> = msg_send![cls, sharedApplication] else { return };
        let Some(windows): Option<Retained<AnyObject>> = msg_send![&*app, windows] else { return };
        let n: usize = msg_send![&*windows, count];
        for i in 0..n {
            let Some(w): Option<Retained<AnyObject>> = msg_send![&*windows, objectAtIndex: i] else { continue };
            let Some(t): Option<Retained<AnyObject>> = msg_send![&*w, title] else { continue };
            let s: *const std::ffi::c_char = msg_send![&*t, UTF8String];
            if s.is_null() || std::ffi::CStr::from_ptr(s).to_string_lossy() != title {
                continue;
            }
            let opaque: Bool = msg_send![&*w, isOpaque];
            if !opaque.as_bool() {
                continue;
            }
            let Some(view): Option<Retained<AnyObject>> = msg_send![&*w, contentView] else { continue };
            let _: () = msg_send![&*view, setWantsLayer: true];
            let Some(layer): Option<Retained<AnyObject>> = msg_send![&*view, layer] else { continue };
            let _: () = msg_send![&*layer, setCornerRadius: radius];
            let _: () = msg_send![&*layer, setMasksToBounds: true];
            let Some(clear): Option<Retained<AnyObject>> = msg_send![color, clearColor] else { continue };
            let _: () = msg_send![&*w, setBackgroundColor: &*clear];
            let _: () = msg_send![&*w, setOpaque: false];
            let _: () = msg_send![&*w, invalidateShadow];
        }
    }
}
