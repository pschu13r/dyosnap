//! The main window while the start page is shown: like the editor's (`editor_window`), a
//! transparent title bar with the page under it, the window buttons in the page's header
//! and the system's light or dark. A picture or video takes the window over from the page
//! and gives it back as it found it.

use super::editor_window::place_window_buttons;
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{NSAppearanceCustomization, NSView, NSWindowStyleMask, NSWindowTitleVisibility};
use objc2_foundation::{NSPoint, NSRect, NSSize};

pub struct HomeWindow {
    view: Retained<NSView>,
    /// The page has had the window.
    applied: bool,
}

impl HomeWindow {
    /// `ns_view` is the view egui draws into (the window's content view).
    ///
    /// # Safety
    /// `ns_view` must point to a live NSView.
    pub unsafe fn new(ns_view: std::ptr::NonNull<std::ffi::c_void>) -> Option<Self> {
        MainThreadMarker::new()?;
        // SAFETY: see above; winit hands out its content view.
        let view: Retained<NSView> = unsafe { Retained::retain(ns_view.cast::<NSView>().as_ptr())? };
        Some(Self { view, applied: false })
    }

    /// Call every frame while the start page is up. `header` is its header's height, in
    /// which the window buttons sit. Cheap when nothing changed.
    pub fn apply(&mut self, header: f64) {
        let Some(window) = self.view.window() else { return };
        let full_screen = window.styleMask().contains(NSWindowStyleMask::FullScreen);
        let before = window.frame();
        let first = !std::mem::replace(&mut self.applied, true);
        // The editor takes these back when it closes, so they are checked every time.
        let bare = !window.styleMask().contains(NSWindowStyleMask::FullSizeContentView);
        // A zoomed window keeps its frame; the new style mask alone would make it shorter.
        // Only asked when it matters: AppKit works out the zoomed frame for it.
        let zoomed = (first || bare) && !full_screen && window.isZoomed();
        // The frame the window is to have once the page lies under the title bar. The first
        // time it gets as high as the content is now, so the page keeps its size.
        let page = if first && !zoomed {
            let height = self.view.frame().size.height;
            let top = before.origin.y + before.size.height;
            NSRect::new(NSPoint::new(before.origin.x, top - height), NSSize::new(before.size.width, height))
        } else {
            before
        };
        if bare {
            window.setStyleMask(window.styleMask() | NSWindowStyleMask::FullSizeContentView);
        }
        if (first || bare) && !full_screen {
            window.setFrame_display(page, true);
        }
        if bare {
            // A new style mask can take the keyboard away from the view (winit does the same).
            window.makeFirstResponder(Some(&self.view));
        }
        if !window.titlebarAppearsTransparent() {
            window.setTitlebarAppearsTransparent(true);
        }
        if window.titleVisibility() != NSWindowTitleVisibility::Hidden {
            window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        }
        // egui sets the window to dark when it first paints; without a look of its own the
        // window follows the system.
        if window.appearance().is_some() {
            window.setAppearance(None);
        }
        // AppKit puts them back when it lays out the title bar.
        if !full_screen {
            place_window_buttons(&window, header, None);
        }
    }
}
