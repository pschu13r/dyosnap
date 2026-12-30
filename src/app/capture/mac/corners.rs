//! Round corners, tooltips and moving for the window of the recording bar.

use objc2::msg_send;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};
use std::cell::RefCell;

/// The windows with exactly this title.
fn windows_titled(title: &str) -> Vec<Retained<AnyObject>> {
    let mut found = Vec::new();
    let Some(cls) = AnyClass::get(c"NSApplication") else {
        return found;
    };
    // SAFETY: Main thread, as AppKit needs: only the app's own frame code gets here. The selectors
    // match AppKit's types, nil results are handled, `i` is below the array's count and no window
    // is closed in the loop. The title's C string is null checked and used while `t` is alive.
    unsafe {
        let Some(app): Option<Retained<AnyObject>> = msg_send![cls, sharedApplication] else {
            return found;
        };
        let Some(windows): Option<Retained<AnyObject>> = msg_send![&*app, windows] else {
            return found;
        };
        let n: usize = msg_send![&*windows, count];
        for i in 0..n {
            let Some(w): Option<Retained<AnyObject>> = msg_send![&*windows, objectAtIndex: i]
            else {
                continue;
            };
            let Some(t): Option<Retained<AnyObject>> = msg_send![&*w, title] else {
                continue;
            };
            let s: *const std::ffi::c_char = msg_send![&*t, UTF8String];
            if !s.is_null() && std::ffi::CStr::from_ptr(s).to_string_lossy() == title {
                found.push(w);
            }
        }
    }
    found
}

/// Puts the top left of the windows with exactly this title at this point, in AppKit's
/// coordinates: y upwards from the bottom of the main screen.
pub(super) fn move_window(title: &str, x: f64, y: f64) {
    for w in windows_titled(title) {
        // SAFETY: Main thread, as AppKit needs: only the app's own frame code gets here. `w` is
        // retained, and the selector takes an NSPoint.
        unsafe {
            let _: () = msg_send![&*w, setFrameTopLeftPoint: NSPoint::new(x, y)];
        }
    }
}

/// Rounds the corners of the windows with exactly this title. What DyoSnap draws into is opaque
/// (as its main window is), so a see-through window would have black corners: instead the layer
/// that holds the drawing is cut to the shape. Only a window not rounded yet is changed, so it
/// can run every frame.
pub(super) fn round_window(title: &str, radius: f64) {
    let Some(color) = AnyClass::get(c"NSColor") else {
        return;
    };
    for w in windows_titled(title) {
        // SAFETY: Main thread, as AppKit needs: only the app's own frame code gets here. `w` and
        // the objects read from it are retained and null checked, and each selector gets the types
        // AppKit declares (BOOL, CGFloat, NSColor).
        unsafe {
            let opaque: Bool = msg_send![&*w, isOpaque];
            if !opaque.as_bool() {
                continue;
            }
            let Some(view): Option<Retained<AnyObject>> = msg_send![&*w, contentView] else {
                continue;
            };
            let _: () = msg_send![&*view, setWantsLayer: true];
            let Some(layer): Option<Retained<AnyObject>> = msg_send![&*view, layer] else {
                continue;
            };
            let _: () = msg_send![&*layer, setCornerRadius: radius];
            let _: () = msg_send![&*layer, setMasksToBounds: true];
            let Some(clear): Option<Retained<AnyObject>> = msg_send![color, clearColor] else {
                continue;
            };
            let _: () = msg_send![&*w, setBackgroundColor: &*clear];
            let _: () = msg_send![&*w, setOpaque: false];
            let _: () = msg_send![&*w, invalidateShadow];
        }
    }
}

/// What the tooltips of a window were made from. The view does not keep its owners, the
/// strings, so they are kept here.
#[derive(Default)]
struct Tips {
    view: usize,
    tips: Vec<(egui::Rect, String)>,
    #[allow(dead_code)]
    owners: Vec<Retained<NSString>>,
}

thread_local! {
    static TIPS: RefCell<Tips> = RefCell::default();
}

/// Gives the window with exactly this title these system tooltips, also while another app is in
/// front, as it is during a recording. The rectangles are in points from the top left. Only a
/// change does anything, so it can run every frame.
pub(super) fn window_tips(title: &str, tips: &[(egui::Rect, String)]) {
    for w in windows_titled(title) {
        // SAFETY: Main thread, as AppKit needs: only the app's own frame code gets here. `w` and
        // its view are live, and the arguments match AppKit's types. The view does not retain a
        // tooltip's owner: the strings are kept in `TIPS` until the tooltips are removed and
        // replaced (there is only one recording bar window).
        unsafe {
            let Some(view): Option<Retained<AnyObject>> = msg_send![&*w, contentView] else {
                continue;
            };
            let id = Retained::as_ptr(&view) as usize;
            if TIPS.with_borrow(|t| t.view == id && t.tips == tips) {
                continue;
            }
            let _: () = msg_send![&*w, setAllowsToolTipsWhenApplicationIsInactive: true];
            let _: () = msg_send![&*view, removeAllToolTips];
            let flipped: Bool = msg_send![&*view, isFlipped];
            let bounds: NSRect = msg_send![&*view, bounds];
            let owners = tips
                .iter()
                .map(|(r, text)| {
                    let y = if flipped.as_bool() { r.min.y } else { bounds.size.height as f32 - r.max.y };
                    let at = NSRect::new(NSPoint::new(r.min.x.into(), y.into()), NSSize::new(r.width().into(), r.height().into()));
                    let owner = NSString::from_str(text);
                    let _: isize = msg_send![&*view, addToolTipRect: at, owner: &*owner, userData: std::ptr::null_mut::<std::ffi::c_void>()];
                    owner
                })
                .collect();
            TIPS.set(Tips {
                view: id,
                tips: tips.to_vec(),
                owners,
            });
        }
    }
}
