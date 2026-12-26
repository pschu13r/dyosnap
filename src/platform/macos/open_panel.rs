//! The system's "open" dialog on its own, without a window of DyoSnap behind it. (`rfd`
//! always makes it a sheet on the main window, which would bring up the start page.)

use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{class, msg_send};
use objc2_foundation::{NSArray, NSString};
use std::cell::RefCell;
use std::path::PathBuf;

thread_local! {
    /// The panel on the screen, if there is one. Main thread only.
    static PANEL: RefCell<Option<Retained<AnyObject>>> = const { RefCell::new(None) };
}

/// Puts the panel on the screen in front again. False if there is none.
pub fn front_open_panel() -> bool {
    PANEL.with_borrow(|panel| {
        let Some(panel) = panel else { return false };
        // SAFETY: the shared application and a live panel, on the main thread.
        unsafe {
            let app: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
            // The old call, as winit uses it for windows: macOS refuses `activate` to a
            // menu-bar app without a window, and the app in front keeps the keyboard.
            let _: () = msg_send![&*app, activateIgnoringOtherApps: true];
            let _: () = msg_send![&**panel, orderFrontRegardless];
            let _: () = msg_send![&**panel, makeKeyWindow];
        }
        true
    })
}

/// Asks for one file of the given types and calls `done` on the main thread with it, or
/// with None if the person cancelled. Then the app they came from gets the focus back.
pub fn pick_file_alone(types: &[&str], done: impl Fn(Option<PathBuf>) + 'static) {
    let types: Vec<_> = types.iter().map(|t| NSString::from_str(t)).collect();
    let types = NSArray::from_retained_slice(&types);
    // SAFETY: documented AppKit calls on the main thread; the block takes the response.
    unsafe {
        let workspace: Retained<AnyObject> = msg_send![class!(NSWorkspace), sharedWorkspace];
        let before: Option<Retained<AnyObject>> = msg_send![&*workspace, frontmostApplication];
        let panel: Retained<AnyObject> = msg_send![class!(NSOpenPanel), openPanel];
        let _: () = msg_send![&*panel, setAllowedFileTypes: &*types];
        let chosen = panel.clone();
        let block = RcBlock::new(move |response: isize| {
            PANEL.take();
            // NSModalResponseOK
            let path = (response == 1).then(|| {
                let url: Option<Retained<AnyObject>> = msg_send![&*chosen, URL];
                let path: Option<Retained<NSString>> = url.and_then(|u| msg_send![&*u, path]);
                path.map(|p| PathBuf::from(p.to_string()))
            });
            let cancelled = path.is_none();
            done(path.flatten());
            if cancelled && let Some(before) = &before {
                give_back(before);
            }
        });
        let _: () = msg_send![&*panel, beginWithCompletionHandler: &*block];
        PANEL.set(Some(panel));
    }
    super::dress_dialogs();
    front_open_panel();
}

/// Hands the focus back to `app`, if DyoSnap still has it.
fn give_back(app: &AnyObject) {
    // SAFETY: the shared application and a running application, on the main thread.
    unsafe {
        let ours: Retained<AnyObject> = msg_send![class!(NSApplication), sharedApplication];
        let active: bool = msg_send![&*ours, isActive];
        if active {
            let _: () = msg_send![&*ours, yieldActivationToApplication: app];
            let _: bool = msg_send![app, activateWithOptions: 0usize];
        }
    }
}
