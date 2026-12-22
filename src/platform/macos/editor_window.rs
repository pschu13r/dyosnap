//! The main window while the picture editor is open: a transparent title bar with the
//! content under it, the window buttons in the middle of the editor's own top bar, the
//! system's light or dark, a size made for the picture and live resizing that keeps its
//! shape. Everything goes back when the editor closes.

use crate::editor::{BOTTOM_STRIP_H, MIN_WINDOW, TOP_BAR_H, window_for};
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{MainThreadMarker, class, msg_send, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSApplication, NSEvent, NSScreen, NSView, NSWindow, NSWindowButton,
    NSWindowStyleMask, NSWindowTitleVisibility,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, ns_string};
use std::cell::Cell;

/// What live resizing keeps: the picture's height over its width, in the one window it
/// applies to.
#[derive(Clone, Copy)]
struct Shape {
    window: usize,
    ratio: f64,
}

/// The window as a live resize found it, and which of its edges are being dragged.
#[derive(Clone, Copy)]
struct Grab {
    size: NSSize,
    sideways: bool,
    upright: bool,
}

thread_local! {
    static SHAPE: Cell<Option<Shape>> = const { Cell::new(None) };
    static GRAB: Cell<Option<Grab>> = const { Cell::new(None) };
}

/// How close to an edge the pointer is when that edge is dragged.
const EDGE_REACH: f64 = 12.0;
const BARS: f64 = (TOP_BAR_H + BOTTOM_STRIP_H) as f64;

/// The height that belongs to `width`.
fn height_for(width: f64, ratio: f64) -> f64 {
    (width * ratio + BARS).max(MIN_WINDOW.y as f64).round()
}

/// The size a live resize may take: the picture keeps its shape between the bars.
fn keep_shape(proposed: NSSize, grab: Grab, ratio: f64) -> NSSize {
    let by_width = proposed.width;
    let by_height = (proposed.height - BARS) / ratio;
    // At a corner the edge that moved further leads.
    let width = match (grab.sideways, grab.upright) {
        (true, false) => by_width,
        (false, true) => by_height,
        _ => {
            if (by_width - grab.size.width).abs() >= (by_height - (grab.size.height - BARS) / ratio).abs() {
                by_width
            } else {
                by_height
            }
        }
    };
    let width = width.max(MIN_WINDOW.x as f64).round();
    NSSize::new(width, height_for(width, ratio))
}

/// `windowWillResize:toSize:`, added to winit's window delegate (which has none).
extern "C-unwind" fn will_resize(_this: &AnyObject, _cmd: Sel, window: &NSWindow, proposed: NSSize) -> NSSize {
    let ptr = std::ptr::from_ref(window) as usize;
    let Some(shape) = SHAPE.get().filter(|s| s.window == ptr) else { return proposed };
    // Only the person's own dragging of an edge: not zoom, tiling or full screen.
    if !window.inLiveResize() || window.styleMask().contains(NSWindowStyleMask::FullScreen) {
        return proposed;
    }
    let grab = GRAB.get().unwrap_or(Grab { size: window.frame().size, sideways: true, upright: true });
    keep_shape(proposed, grab, shape.ratio)
}

/// `mouseDownCanMoveWindow`, added to winit's view: without it AppKit moves the window by
/// any drag in the title bar area, also one on the editor's buttons there. egui asks for
/// the move itself, on the free parts of the bar.
extern "C-unwind" fn can_move_window(_this: &AnyObject, _cmd: Sel) -> Bool {
    Bool::NO
}

/// Adds `name` to `class`; does nothing if the class has it already.
///
/// # Safety
/// `imp` and `types` must describe the method `name` stands for.
unsafe fn add_method(class: &AnyClass, name: Sel, imp: Imp, types: &std::ffi::CStr) {
    // SAFETY: see above.
    unsafe {
        objc2::ffi::class_addMethod(std::ptr::from_ref(class).cast_mut(), name, imp, types.as_ptr());
    }
}

/// Teaches winit's view and window delegate the two things they lack.
fn extend_winit(view: &NSView, window: &NSWindow) {
    // SAFETY: the signatures and type strings are those of the two methods.
    unsafe {
        let imp: Imp = std::mem::transmute(can_move_window as extern "C-unwind" fn(&AnyObject, Sel) -> Bool);
        add_method(view.class(), sel!(mouseDownCanMoveWindow), imp, c"B@:");
        let delegate: Option<Retained<AnyObject>> = msg_send![window, delegate];
        let Some(delegate) = delegate else { return };
        let imp: Imp = std::mem::transmute(
            will_resize as extern "C-unwind" fn(&AnyObject, Sel, &NSWindow, NSSize) -> NSSize,
        );
        add_method(delegate.class(), sel!(windowWillResize:toSize:), imp, c"{CGSize=dd}@:@{CGSize=dd}");
        // AppKit notes what a delegate answers to when it is set.
        let none: Option<&AnyObject> = None;
        let _: () = msg_send![window, setDelegate: none];
        let _: () = msg_send![window, setDelegate: &*delegate];
    }
}

/// Notes which edges are dragged when a live resize starts. Returns the observer token.
fn watch_live_resize(window: &NSWindow) -> Option<Retained<AnyObject>> {
    let ptr = std::ptr::from_ref(window) as usize;
    let block = RcBlock::new(move |note: std::ptr::NonNull<AnyObject>| {
        // SAFETY: a live NSNotification whose object is the window watched.
        let window: Option<Retained<NSWindow>> = unsafe { msg_send![note.as_ref(), object] };
        let Some(window) = window.filter(|w| std::ptr::from_ref(&**w) as usize == ptr) else { return };
        let (f, m) = (window.frame(), NSEvent::mouseLocation());
        let sideways = (m.x - f.origin.x).abs() < EDGE_REACH || (m.x - f.origin.x - f.size.width).abs() < EDGE_REACH;
        let upright = (m.y - f.origin.y).abs() < EDGE_REACH || (m.y - f.origin.y - f.size.height).abs() < EDGE_REACH;
        GRAB.set(Some(Grab { size: f.size, sideways, upright }));
    });
    let name = ns_string!("NSWindowWillStartLiveResizeNotification");
    let queue: Option<&AnyObject> = None;
    // SAFETY: plain Foundation calls; the block takes the notification.
    unsafe {
        let center: Retained<AnyObject> = msg_send![class!(NSNotificationCenter), defaultCenter];
        msg_send![&*center, addObserverForName: name, object: window, queue: queue, usingBlock: &*block]
    }
}

const TITLE_BUTTONS: [NSWindowButton; 3] =
    [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton];

/// The window as it was before the editor took it.
struct Saved {
    appearance: Option<Retained<NSAppearance>>,
    title_h: f64,
    title_buttons: [NSPoint; 3],
    /// Not set if the window was in full screen.
    frame: Option<NSRect>,
    min_size: NSSize,
}

pub struct EditorWindow {
    view: Retained<NSView>,
    saved: Option<Saved>,
    /// The picture the window was sized for: its number and size in points.
    sized_for: (u64, [f32; 2]),
    _observer: Option<Retained<AnyObject>>,
}

impl EditorWindow {
    /// `ns_view` is the view egui draws into (the window's content view).
    ///
    /// # Safety
    /// `ns_view` must point to a live NSView.
    pub unsafe fn new(ns_view: std::ptr::NonNull<std::ffi::c_void>) -> Option<Self> {
        MainThreadMarker::new()?;
        // SAFETY: see above; winit hands out its content view.
        let view: Retained<NSView> = unsafe { Retained::retain(ns_view.cast::<NSView>().as_ptr())? };
        let window = view.window()?;
        extend_winit(&view, &window);
        let observer = watch_live_resize(&window);
        Some(Self { view, saved: None, sized_for: (0, [0.0; 2]), _observer: observer })
    }

    /// Call every frame. `open` is the picture in the editor: its number (a new one for
    /// every picture opened), size in pixels and pixels per point. Cheap when nothing
    /// changed.
    pub fn sync(&mut self, open: Option<(u64, [u32; 2], f32)>) {
        let Some(window) = self.view.window() else { return };
        let Some((serial, px, ppp)) = open else {
            self.leave(&window);
            return;
        };
        let scale = ppp.max(window.backingScaleFactor() as f32);
        let natural = [px[0] as f32 / scale, px[1] as f32 / scale];
        let entering = self.saved.is_none();
        if entering {
            self.enter(&window);
        }
        if entering || self.sized_for != (serial, natural) {
            // A new picture opens in the middle of the screen; a changed one keeps its place.
            self.place(&window, natural, entering || self.sized_for.0 != serial);
            self.sized_for = (serial, natural);
        }
        // egui sets the window to dark when it first paints, so this is checked every
        // frame: without a look of its own the window follows the system.
        if let Some(a) = window.appearance() {
            if let Some(s) = &mut self.saved {
                s.appearance = Some(a);
            }
            window.setAppearance(None);
        }
        // AppKit puts them back when it lays out the title bar, so check every frame.
        if !window.styleMask().contains(NSWindowStyleMask::FullScreen) {
            place_window_buttons(&window, TOP_BAR_H as f64, None);
        }
    }

    fn enter(&mut self, window: &NSWindow) {
        let full_screen = window.styleMask().contains(NSWindowStyleMask::FullScreen);
        // SAFETY: the title bar view and its container stay as long as the window.
        let title_h = window
            .standardWindowButton(NSWindowButton::CloseButton)
            .and_then(|b| unsafe { b.superview().and_then(|v| v.superview()) })
            .map_or(28.0, |v| v.frame().size.height);
        let title_buttons = TITLE_BUTTONS
            .map(|b| window.standardWindowButton(b).map_or(NSPoint::new(0.0, 0.0), |b| b.frame().origin));
        self.saved = Some(Saved {
            appearance: None,
            title_h,
            title_buttons,
            frame: (!full_screen).then(|| window.frame()),
            min_size: window.contentMinSize(),
        });
        window.setStyleMask(window.styleMask() | NSWindowStyleMask::FullSizeContentView);
        window.setTitlebarAppearsTransparent(true);
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setContentMinSize(NSSize::new(MIN_WINDOW.x as f64, MIN_WINDOW.y as f64));
        // A new style mask can take the keyboard away from the view (winit does the same).
        window.makeFirstResponder(Some(&self.view));
    }

    /// Sizes the window for a picture of `natural` points, unless the person made it full
    /// screen or zoomed it: then the picture is fitted into what they chose.
    fn place(&self, window: &NSWindow, natural: [f32; 2], on_screen_centre: bool) {
        let Some(mtm) = MainThreadMarker::new() else { return };
        let Some(screen) = window.screen().or_else(|| NSScreen::mainScreen(mtm)) else { return };
        let area = screen.visibleFrame();
        let free = egui::vec2(area.size.width as f32, area.size.height as f32);
        let (size, flush) = window_for(egui::vec2(natural[0], natural[1]), free);
        SHAPE.set(flush.then(|| Shape {
            window: std::ptr::from_ref(window) as usize,
            ratio: (natural[1] / natural[0]) as f64,
        }));
        GRAB.set(None);
        if window.styleMask().contains(NSWindowStyleMask::FullScreen) || window.isZoomed() {
            return;
        }
        let (w, h) = (size.x as f64, size.y as f64);
        let old = window.frame();
        let (cx, cy) = if on_screen_centre {
            (area.origin.x + area.size.width / 2.0, area.origin.y + area.size.height / 2.0)
        } else {
            (old.origin.x + old.size.width / 2.0, old.origin.y + old.size.height / 2.0)
        };
        // Inside the screen; a window larger than it starts at its top left.
        let x = (cx - w / 2.0).min(area.origin.x + area.size.width - w).max(area.origin.x);
        let y = (cy - h / 2.0).max(area.origin.y).min(area.origin.y + area.size.height - h);
        window.setFrame_display(rect(x.round(), y.round(), w, h), true);
    }

    fn leave(&mut self, window: &NSWindow) {
        let Some(saved) = self.saved.take() else { return };
        SHAPE.set(None);
        window.setStyleMask(window.styleMask() & !NSWindowStyleMask::FullSizeContentView);
        window.setTitlebarAppearsTransparent(false);
        window.setTitleVisibility(NSWindowTitleVisibility::Visible);
        window.setAppearance(saved.appearance.as_deref());
        window.setContentMinSize(saved.min_size);
        if let Some(frame) = saved.frame
            && !window.styleMask().contains(NSWindowStyleMask::FullScreen)
        {
            window.setFrame_display(frame, true);
        }
        window.makeFirstResponder(Some(&self.view));
        place_window_buttons(window, saved.title_h, Some(saved.title_buttons));
    }
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

/// Makes the title bar `height` high and puts the window buttons in its middle, or back
/// to `origins`.
fn place_window_buttons(window: &NSWindow, height: f64, origins: Option<[NSPoint; 3]>) {
    let Some(close) = window.standardWindowButton(NSWindowButton::CloseButton) else { return };
    // SAFETY: the title bar view and its container stay as long as the window.
    let Some(container) = (unsafe { close.superview().and_then(|v| v.superview()) }) else { return };
    let want = rect(0.0, window.frame().size.height - height, window.frame().size.width, height);
    if container.frame() != want {
        container.setFrame(want);
    }
    for (i, kind) in TITLE_BUTTONS.into_iter().enumerate() {
        let Some(b) = window.standardWindowButton(kind) else { continue };
        let at = origins.map(|o| o[i]).unwrap_or_else(|| {
            NSPoint::new(20.0 + i as f64 * 23.0, (height - b.frame().size.height) / 2.0)
        });
        if b.frame().origin != at {
            b.setFrameOrigin(at);
        }
    }
}

/// Whether macOS is set to dark. (The main window's own look is set by egui.)
pub fn system_is_dark() -> bool {
    let Some(mtm) = MainThreadMarker::new() else { return true };
    let name = NSApplication::sharedApplication(mtm).effectiveAppearance().name();
    name.containsString(ns_string!("Dark"))
}

/// A double click on a free part of the title bar does what the person chose for Mac
/// windows (System Settings, Desktop & Dock): zoom, unless it says otherwise.
pub fn title_bar_double_click(window_view: &EditorWindow) {
    let Some(window) = window_view.view.window() else { return };
    // SAFETY: plain Foundation calls.
    let choice: Option<Retained<NSString>> = unsafe {
        let defaults: Retained<AnyObject> = msg_send![class!(NSUserDefaults), standardUserDefaults];
        msg_send![&*defaults, stringForKey: ns_string!("AppleActionOnDoubleClick")]
    };
    match choice.map(|s| s.to_string()).as_deref() {
        Some("None") => {}
        Some("Minimize") => window.miniaturize(None),
        _ => window.performZoom(None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grab(sideways: bool, upright: bool) -> Grab {
        Grab { size: NSSize::new(1000.0, 624.0), sideways, upright }
    }

    #[test]
    fn a_dragged_side_sets_the_height() {
        let s = keep_shape(NSSize::new(1200.0, 624.0), grab(true, false), 0.5);
        assert_eq!((s.width, s.height), (1200.0, 724.0));
    }

    #[test]
    fn a_dragged_top_or_bottom_sets_the_width() {
        let s = keep_shape(NSSize::new(1000.0, 724.0), grab(false, true), 0.5);
        assert_eq!((s.width, s.height), (1200.0, 724.0));
    }

    #[test]
    fn a_corner_follows_the_edge_that_moved_further() {
        let s = keep_shape(NSSize::new(1010.0, 824.0), grab(true, true), 0.5);
        assert_eq!((s.width, s.height), (1400.0, 824.0));
    }

    #[test]
    fn never_smaller_than_the_bars_need() {
        let s = keep_shape(NSSize::new(300.0, 624.0), grab(true, false), 0.5);
        assert_eq!((s.width, s.height), (772.0, 510.0));
    }
}
