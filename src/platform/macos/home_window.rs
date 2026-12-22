//! The main window while the start page is shown: like the editor's (`editor_window`), a
//! transparent title bar with the page under it, the window buttons in the page's header
//! and the system's light or dark. The window itself is as large as the page; everything
//! goes back when a video takes the window.

use super::editor_window::{place_window_buttons, title_bar};
use objc2::MainThreadMarker;
use objc2::rc::Retained;
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSView, NSWindowStyleMask, NSWindowTitleVisibility,
};
use objc2_foundation::{NSPoint, NSRect, NSSize};

/// The size of the window in the design.
const PAGE_SIZE: (f64, f64) = (980.0, 620.0);

/// The window as it was before the start page took it.
struct Saved {
    appearance: Option<Retained<NSAppearance>>,
    /// The title bar's height and the window buttons' places; not read in full screen.
    title: Option<(f64, [NSPoint; 3])>,
    /// The title bar's height: how much shorter the window is while the page lies under it.
    title_h: f64,
}

pub struct HomeWindow {
    view: Retained<NSView>,
    saved: Option<Saved>,
    /// A video has had the window since the page was up.
    away: bool,
    /// The page's frame from before that video; the page gets it back.
    page_frame: Option<NSRect>,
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
        Some(Self { view, saved: None, away: false, page_frame: None })
    }

    /// Call every frame while the start page is up. `header` is its header's height, in
    /// which the window buttons sit. Cheap when nothing changed.
    pub fn apply(&mut self, header: f64) {
        let Some(window) = self.view.window() else { return };
        let full_screen = window.styleMask().contains(NSWindowStyleMask::FullScreen);
        let before = window.frame();
        let first = self.saved.is_none();
        // The editor takes these back when it closes, so they are checked every time.
        let bare = !window.styleMask().contains(NSWindowStyleMask::FullSizeContentView);
        // A window in full screen or zoomed keeps its frame. Only asked when it matters:
        // AppKit works out the zoomed frame for it.
        let fixed = (first || bare) && (full_screen || window.isZoomed());
        // The frame the window is to have once the page lies under the title bar.
        let mut page = before;
        if first {
            let title = if full_screen { None } else { title_bar(&window) };
            // As high as the content is now, so the page keeps its size.
            let content = self.view.frame().size.height;
            let title_h = if fixed { 0.0 } else { before.size.height - content };
            self.saved = Some(Saved { appearance: None, title, title_h });
            page = match self.page_frame.take() {
                Some(frame) => frame,
                // A video that came first left its own size behind.
                None if std::mem::take(&mut self.away) => with_size(before, PAGE_SIZE.0, PAGE_SIZE.1),
                None => with_size(before, before.size.width, content),
            };
        }
        if bare {
            window.setStyleMask(window.styleMask() | NSWindowStyleMask::FullSizeContentView);
        }
        if (first || bare) && !fixed {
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
        if let Some(a) = window.appearance() {
            if let Some(s) = &mut self.saved {
                s.appearance = Some(a);
            }
            window.setAppearance(None);
        }
        // AppKit puts them back when it lays out the title bar.
        if !full_screen {
            if let Some(s) = &mut self.saved
                && s.title.is_none()
            {
                s.title = title_bar(&window);
            }
            place_window_buttons(&window, header, None);
        }
    }

    /// Gives the window its normal title bar back.
    pub fn restore(&mut self) {
        self.away = true;
        let Some(saved) = self.saved.take() else { return };
        let Some(window) = self.view.window() else { return };
        let full_screen = window.styleMask().contains(NSWindowStyleMask::FullScreen);
        // The page was as high as the window; the content keeps that below the title bar.
        let before = window.frame();
        window.setStyleMask(window.styleMask() & !NSWindowStyleMask::FullSizeContentView);
        window.setTitlebarAppearsTransparent(false);
        window.setTitleVisibility(NSWindowTitleVisibility::Visible);
        window.setAppearance(saved.appearance.as_deref());
        if !full_screen && !window.isZoomed() {
            self.page_frame = Some(before);
            window.setFrame_display(with_size(before, before.size.width, before.size.height + saved.title_h), true);
        }
        window.makeFirstResponder(Some(&self.view));
        if let Some((height, origins)) = saved.title.filter(|_| !full_screen) {
            place_window_buttons(&window, height, Some(origins));
        }
    }
}

/// `frame` in another size, its top left corner staying where it is.
fn with_size(frame: NSRect, width: f64, height: f64) -> NSRect {
    let top = frame.origin.y + frame.size.height;
    NSRect::new(NSPoint::new(frame.origin.x, top - height), NSSize::new(width, height))
}
