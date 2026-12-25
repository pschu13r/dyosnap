//! The main window while the picture editor is open: a transparent title bar with the
//! content under it, the window buttons in the middle of the editor's own top bar, the
//! system's light or dark and a size made for the picture. The picture window resizes
//! freely; the video window keeps the video's shape while it is resized. Everything goes
//! back when the editor closes.

use crate::editor::{MIN_WINDOW, TOP_BAR_H, natural_size, window_for};
use crate::video;
use block2::RcBlock;
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, Imp, Sel};
use objc2::{MainThreadMarker, class, msg_send, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSApplication, NSEvent, NSScreen, NSView, NSWindow,
    NSWindowAnimationBehavior, NSWindowButton, NSWindowStyleMask, NSWindowTitleVisibility,
};
use objc2_foundation::{NSPoint, NSRect, NSSize, NSString, ns_string};
use std::cell::Cell;

/// What live resizing of the video window keeps: the video's height over its width, in the
/// one window it applies to.
#[derive(Clone, Copy)]
struct Shape {
    window: usize,
    ratio: f64,
}

/// The window as a live resize found it, and which of its edges are being dragged.
#[derive(Clone, Copy)]
struct Grab {
    frame: NSRect,
    sideways: bool,
    upright: bool,
    left: bool,
    top: bool,
}

thread_local! {
    static SHAPE: Cell<Option<Shape>> = const { Cell::new(None) };
    static GRAB: Cell<Option<Grab>> = const { Cell::new(None) };
    // Full screen. AppKit restores the frame the window had when it went there, so what
    // the window needs instead is applied once it is back.
    /// The window's frame when it last went to full screen.
    static BEFORE_FULL: Cell<Option<NSRect>> = const { Cell::new(None) };
    /// The frame from before the editor, if the editor closed while in full screen.
    static PENDING: Cell<Option<NSRect>> = const { Cell::new(None) };
    /// The window has come back from full screen since a picture could not be placed.
    static LEFT_FULL: Cell<bool> = const { Cell::new(false) };
    /// The window shows a video, not a picture: its strip is higher and it is always dark.
    static VIDEO: Cell<bool> = const { Cell::new(false) };
}

/// How close to an edge the pointer is when that edge is dragged.
const EDGE_REACH: f64 = 12.0;
/// The height of the bars above and below the video.
const BARS: f64 = (TOP_BAR_H + video::STRIP_H) as f64;

/// The ratio (height over width) live resizing keeps for content of `natural` points that
/// fills its window exactly (`flush`). Only a video has one: the picture window is free.
fn ratio_to_keep(video: bool, flush: bool, natural: [f32; 2]) -> Option<f64> {
    (video && flush).then(|| (natural[1] / natural[0]) as f64)
}

/// The height that belongs to `width`.
fn height_for(width: f64, ratio: f64) -> f64 {
    (width * ratio + BARS).max(MIN_WINDOW.y as f64).round()
}

/// How large a live resize may make the window: up to the edges of the screen's visible
/// `area`, seen from the edges that stay put, so the tool pill never leaves the screen.
fn room(grab: Grab, area: NSRect) -> NSSize {
    let f = grab.frame;
    let width = if grab.sideways && grab.left {
        f.origin.x + f.size.width - area.origin.x
    } else {
        area.origin.x + area.size.width - f.origin.x
    };
    let height = if grab.upright && grab.top {
        area.origin.y + area.size.height - f.origin.y
    } else {
        f.origin.y + f.size.height - area.origin.y
    };
    // A window already over an edge keeps its size; none gets larger than the screen.
    NSSize::new(
        width.max(f.size.width).min(area.size.width),
        height.max(f.size.height).min(area.size.height),
    )
}

/// The size a live resize of the video window may take: the video keeps its shape between the bars, and the
/// window stays within `room`.
fn keep_shape(proposed: NSSize, grab: Grab, ratio: f64, room: NSSize) -> NSSize {
    let by_width = proposed.width;
    let by_height = (proposed.height - BARS) / ratio;
    // At a corner the edge that moved further leads.
    let width = match (grab.sideways, grab.upright) {
        (true, false) => by_width,
        (false, true) => by_height,
        _ => {
            let was = grab.frame.size;
            if (by_width - was.width).abs() >= (by_height - (was.height - BARS) / ratio).abs() {
                by_width
            } else {
                by_height
            }
        }
    };
    let widest = room.width.min((room.height - BARS) / ratio).floor();
    let width = width.round().min(widest).max(MIN_WINDOW.x as f64);
    NSSize::new(width, height_for(width, ratio).min(room.height))
}

/// `windowWillResize:toSize:`, added to winit's window delegate (which has none).
extern "C-unwind" fn will_resize(
    _this: &AnyObject,
    _cmd: Sel,
    window: &NSWindow,
    proposed: NSSize,
) -> NSSize {
    let ptr = std::ptr::from_ref(window) as usize;
    let Some(shape) = SHAPE.get().filter(|s| s.window == ptr) else {
        return proposed;
    };
    // Only the person's own dragging of an edge: not zoom, tiling or full screen.
    if !window.inLiveResize() || window.styleMask().contains(NSWindowStyleMask::FullScreen) {
        return proposed;
    }
    let grab = GRAB.get().unwrap_or(Grab {
        frame: window.frame(),
        sideways: true,
        upright: true,
        left: false,
        top: false,
    });
    let room = window
        .screen()
        .map_or(NSSize::new(f64::MAX, f64::MAX), |s| {
            room(grab, s.visibleFrame())
        });
    keep_shape(proposed, grab, shape.ratio, room)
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
        objc2::ffi::class_addMethod(
            std::ptr::from_ref(class).cast_mut(),
            name,
            imp,
            types.as_ptr(),
        );
    }
}

/// Teaches winit's view and window delegate the two things they lack.
fn extend_winit(view: &NSView, window: &NSWindow) {
    // SAFETY: the signatures and type strings are those of the two methods.
    unsafe {
        let imp: Imp =
            std::mem::transmute(can_move_window as extern "C-unwind" fn(&AnyObject, Sel) -> Bool);
        add_method(view.class(), sel!(mouseDownCanMoveWindow), imp, c"B@:");
        let delegate: Option<Retained<AnyObject>> = msg_send![window, delegate];
        let Some(delegate) = delegate else { return };
        let imp: Imp = std::mem::transmute(
            will_resize as extern "C-unwind" fn(&AnyObject, Sel, &NSWindow, NSSize) -> NSSize,
        );
        add_method(
            delegate.class(),
            sel!(windowWillResize:toSize:),
            imp,
            c"{CGSize=dd}@:@{CGSize=dd}",
        );
        // AppKit notes what a delegate answers to when it is set.
        let none: Option<&AnyObject> = None;
        let _: () = msg_send![window, setDelegate: none];
        let _: () = msg_send![window, setDelegate: &*delegate];
    }
}

/// Calls `f` whenever `window` posts the notification `name`. Returns the observer token.
fn observe(
    window: &NSWindow,
    name: &NSString,
    f: impl Fn(&NSWindow) + 'static,
) -> Option<Retained<AnyObject>> {
    let ptr = std::ptr::from_ref(window) as usize;
    let block = RcBlock::new(move |note: std::ptr::NonNull<AnyObject>| {
        // SAFETY: a live NSNotification whose object is the window watched.
        let window: Option<Retained<NSWindow>> = unsafe { msg_send![note.as_ref(), object] };
        if let Some(window) = window.filter(|w| std::ptr::from_ref(&**w) as usize == ptr) {
            f(&window);
        }
    });
    let queue: Option<&AnyObject> = None;
    // SAFETY: plain Foundation calls; the block takes the notification.
    unsafe {
        let center: Retained<AnyObject> = msg_send![class!(NSNotificationCenter), defaultCenter];
        msg_send![&*center, addObserverForName: name, object: window, queue: queue, usingBlock: &*block]
    }
}

/// Notes which edges are dragged when a live resize starts.
fn note_grab(window: &NSWindow) {
    let (f, m) = (window.frame(), NSEvent::mouseLocation());
    let near = |a: f64, b: f64| (a - b).abs() < EDGE_REACH;
    let (left, right) = (near(m.x, f.origin.x), near(m.x, f.origin.x + f.size.width));
    let (bottom, top) = (near(m.y, f.origin.y), near(m.y, f.origin.y + f.size.height));
    GRAB.set(Some(Grab {
        frame: f,
        sideways: left || right,
        upright: bottom || top,
        left,
        top,
    }));
}

/// Watches live resizing and full screen.
fn watch(window: &NSWindow) -> [Option<Retained<AnyObject>>; 3] {
    [
        observe(
            window,
            ns_string!("NSWindowWillStartLiveResizeNotification"),
            note_grab,
        ),
        observe(
            window,
            ns_string!("NSWindowWillEnterFullScreenNotification"),
            |w| BEFORE_FULL.set(Some(w.frame())),
        ),
        observe(
            window,
            ns_string!("NSWindowDidExitFullScreenNotification"),
            |w| {
                if let Some(frame) = PENDING.take() {
                    w.setFrame_display(frame, true);
                }
                LEFT_FULL.set(true);
            },
        ),
    ]
}

const TITLE_BUTTONS: [NSWindowButton; 3] = [
    NSWindowButton::CloseButton,
    NSWindowButton::MiniaturizeButton,
    NSWindowButton::ZoomButton,
];

/// The window as it was before the editor took it.
struct Saved {
    appearance: Option<Retained<NSAppearance>>,
    /// The title bar's height and the window buttons' places; not read in full screen,
    /// where they are elsewhere.
    title: Option<(f64, [NSPoint; 3])>,
    /// The frame outside full screen.
    frame: Option<NSRect>,
    min_size: NSSize,
}

pub struct EditorWindow {
    view: Retained<NSView>,
    saved: Option<Saved>,
    /// The picture the window was sized for: its number, size in pixels and pixels per
    /// point. Nothing of the screen: moved to another one, the window keeps its size.
    sized_for: (u64, [u32; 2], f32),
    /// Full screen or zoom kept the window from being sized for that picture.
    unplaced: bool,
    _observers: [Option<Retained<AnyObject>>; 3],
}

impl EditorWindow {
    /// `ns_view` is the view egui draws into (the window's content view).
    ///
    /// # Safety
    /// `ns_view` must point to a live NSView.
    pub unsafe fn new(ns_view: std::ptr::NonNull<std::ffi::c_void>) -> Option<Self> {
        MainThreadMarker::new()?;
        // SAFETY: see above; winit hands out its content view.
        let view: Retained<NSView> =
            unsafe { Retained::retain(ns_view.cast::<NSView>().as_ptr())? };
        let window = view.window()?;
        extend_winit(&view, &window);
        let observers = watch(&window);
        Some(Self {
            view,
            saved: None,
            sized_for: (0, [0; 2], 0.0),
            unplaced: false,
            _observers: observers,
        })
    }

    /// Takes the window off the screen at once, with what it shows now. Without
    /// `NSWindowAnimationBehaviorNone` AppKit fades it out for about a quarter of a second,
    /// and what is drawn into it meanwhile (the start page) is seen.
    pub fn take_off_screen(&self) {
        let Some(window) = self.view.window() else {
            return;
        };
        window.setAnimationBehavior(NSWindowAnimationBehavior::None);
        window.orderOut(None);
        // Now: what is drawn next goes to the screen before the end of this turn.
        if let Some(cls) = AnyClass::get(c"CATransaction") {
            // SAFETY: +[CATransaction flush] takes no arguments and returns nothing.
            let _: () = unsafe { msg_send![cls, flush] };
        }
    }

    /// The window is about to be shown again: it opens as any window does.
    pub fn restore_animation(&self) {
        if let Some(window) = self.view.window() {
            window.setAnimationBehavior(NSWindowAnimationBehavior::Default);
        }
    }

    /// Whether `sync` is given a video. Call it before `sync`.
    pub fn set_video(&mut self, video: bool) {
        VIDEO.set(video);
    }

    /// Call every frame. `open` is the picture in the editor: its number (a new one for
    /// every picture opened), size in pixels and pixels per point. `on`: for a new capture
    /// or recording, what was taken (global points); the window opens on that screen.
    /// Cheap when nothing changed.
    pub fn sync(&mut self, open: Option<(u64, [u32; 2], f32)>, on: Option<egui::Rect>) {
        let Some(window) = self.view.window() else {
            return;
        };
        let Some((serial, px, ppp)) = open else {
            self.leave(&window);
            return;
        };
        let entering = self.saved.is_none();
        if entering {
            self.enter(&window);
        }
        let changed = entering || self.sized_for != (serial, px, ppp);
        // Back from a full screen that hid the start page: the frame AppKit restored is not
        // the picture's.
        if changed || (self.unplaced && LEFT_FULL.take()) {
            // A new picture opens in the middle of the screen; a changed one keeps its place.
            let centre = entering || !changed || self.sized_for.0 != serial;
            self.unplaced = !self.place(&window, natural_size(px, ppp).into(), centre, on);
            LEFT_FULL.set(false);
            self.sized_for = (serial, px, ppp);
        }
        // egui sets the window to dark when it first paints, so this is checked every
        // frame.
        if VIDEO.get() {
            // The video window is dark whatever the system says.
            if let Some(s) = &mut self.saved
                && s.appearance.is_none()
            {
                s.appearance = window.appearance();
            }
            if window
                .appearance()
                .is_none_or(|a| !a.name().containsString(ns_string!("Dark")))
            {
                window.setAppearance(
                    NSAppearance::appearanceNamed(ns_string!("NSAppearanceNameDarkAqua"))
                        .as_deref(),
                );
            }
        } else if let Some(a) = dress(&window)
            && let Some(s) = &mut self.saved
        {
            s.appearance = Some(a);
        }
        // AppKit puts them back when it lays out the title bar, so check every frame.
        if !window.styleMask().contains(NSWindowStyleMask::FullScreen) {
            if let Some(s) = &mut self.saved
                && s.title.is_none()
            {
                s.title = title_bar(&window);
            }
            place_window_buttons(&window, TOP_BAR_H as f64, None);
        }
    }

    fn enter(&mut self, window: &NSWindow) {
        let full_screen = window.styleMask().contains(NSWindowStyleMask::FullScreen);
        // A frame still waiting for the end of full screen is the one from before the editor.
        let frame = PENDING.take().or_else(|| {
            if full_screen {
                BEFORE_FULL.get()
            } else {
                Some(window.frame())
            }
        });
        let title = if full_screen { None } else { title_bar(window) };
        self.saved = Some(Saved {
            appearance: None,
            title,
            frame,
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
    /// screen or zoomed it: then the picture is fitted into what they chose, and this
    /// returns false. It goes to the screen of `on`, if that is still there, else it stays
    /// on its own.
    fn place(
        &self,
        window: &NSWindow,
        natural: [f32; 2],
        on_screen_centre: bool,
        on: Option<egui::Rect>,
    ) -> bool {
        let Some(mtm) = MainThreadMarker::new() else {
            return false;
        };
        let current = window.screen();
        let target = on.and_then(|area| screen_of(mtm, area));
        // A zoomed window moves all the same when the capture was on another screen.
        let moves = target
            .as_ref()
            .zip(current.as_ref())
            .is_some_and(|(t, c)| t.frame() != c.frame());
        let Some(screen) = target.or(current).or_else(|| NSScreen::mainScreen(mtm)) else {
            return false;
        };
        let area = screen.visibleFrame();
        let free = egui::vec2(area.size.width as f32, area.size.height as f32);
        let fit = if VIDEO.get() {
            video::window_for
        } else {
            window_for
        };
        let (size, flush) = fit(egui::vec2(natural[0], natural[1]), free);
        let shape = ratio_to_keep(VIDEO.get(), flush, natural);
        SHAPE.set(shape.map(|ratio| Shape {
            window: std::ptr::from_ref(window) as usize,
            ratio,
        }));
        GRAB.set(None);
        if window.styleMask().contains(NSWindowStyleMask::FullScreen)
            || (!moves && window.isZoomed())
        {
            return false;
        }
        let (w, h) = (size.x as f64, size.y as f64);
        let old = window.frame();
        let (cx, cy) = if on_screen_centre {
            (
                area.origin.x + area.size.width / 2.0,
                area.origin.y + area.size.height / 2.0,
            )
        } else {
            (
                old.origin.x + old.size.width / 2.0,
                old.origin.y + old.size.height / 2.0,
            )
        };
        // Inside the screen; a window larger than it starts at its top left.
        let x = (cx - w / 2.0)
            .min(area.origin.x + area.size.width - w)
            .max(area.origin.x);
        let y = (cy - h / 2.0)
            .max(area.origin.y)
            .min(area.origin.y + area.size.height - h);
        window.setFrame_display(rect(x.round(), y.round(), w, h), true);
        true
    }

    fn leave(&mut self, window: &NSWindow) {
        let Some(saved) = self.saved.take() else {
            return;
        };
        SHAPE.set(None);
        window.setStyleMask(window.styleMask() & !NSWindowStyleMask::FullSizeContentView);
        window.setTitlebarAppearsTransparent(false);
        window.setTitleVisibility(NSWindowTitleVisibility::Visible);
        window.setAppearance(saved.appearance.as_deref());
        window.setContentMinSize(saved.min_size);
        let full_screen = window.styleMask().contains(NSWindowStyleMask::FullScreen);
        if full_screen {
            PENDING.set(saved.frame);
        } else if let Some(frame) = saved.frame {
            window.setFrame_display(frame, true);
        }
        window.makeFirstResponder(Some(&self.view));
        // In full screen AppKit lays the title bar out again on the way out.
        if let Some((height, origins)) = saved.title.filter(|_| !full_screen) {
            place_window_buttons(window, height, Some(origins));
        }
    }
}

/// The index of the screen that holds the middle of `area`; `None` if no screen does any
/// more. Both in global points, the origin at the top left of the first screen.
fn screen_for(screens: &[egui::Rect], area: egui::Rect) -> Option<usize> {
    screens.iter().position(|s| s.contains(area.center()))
}

/// The screen `area` (see `screen_for`) is on.
fn screen_of(mtm: MainThreadMarker, area: egui::Rect) -> Option<Retained<NSScreen>> {
    let screens = NSScreen::screens(mtm).to_vec();
    // AppKit counts upwards from the bottom of the first screen.
    let first = screens.first()?.frame();
    let top = first.origin.y + first.size.height;
    let frames: Vec<egui::Rect> = screens
        .iter()
        .map(|s| {
            let f = s.frame();
            let min = egui::pos2(f.origin.x as f32, (top - f.origin.y - f.size.height) as f32);
            egui::Rect::from_min_size(min, egui::vec2(f.size.width as f32, f.size.height as f32))
        })
        .collect();
    screen_for(&frames, area).map(|i| screens[i].clone())
}

fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

/// The title bar's height and where the window buttons are in it.
fn title_bar(window: &NSWindow) -> Option<(f64, [NSPoint; 3])> {
    let close = window.standardWindowButton(NSWindowButton::CloseButton)?;
    // SAFETY: the title bar view and its container stay as long as the window.
    let container = unsafe { close.superview().and_then(|v| v.superview()) }?;
    let origins = TITLE_BUTTONS.map(|b| {
        window
            .standardWindowButton(b)
            .map_or(NSPoint::new(0.0, 0.0), |b| b.frame().origin)
    });
    Some((container.frame().size.height, origins))
}

/// Makes the title bar `height` high and puts the window buttons in its middle, or back
/// to `origins`.
pub(super) fn place_window_buttons(window: &NSWindow, height: f64, origins: Option<[NSPoint; 3]>) {
    let Some(close) = window.standardWindowButton(NSWindowButton::CloseButton) else {
        return;
    };
    // SAFETY: the title bar view and its container stay as long as the window.
    let Some(container) = (unsafe { close.superview().and_then(|v| v.superview()) }) else {
        return;
    };
    let want = rect(
        0.0,
        window.frame().size.height - height,
        window.frame().size.width,
        height,
    );
    if container.frame() != want {
        container.setFrame(want);
    }
    for (i, kind) in TITLE_BUTTONS.into_iter().enumerate() {
        let Some(b) = window.standardWindowButton(kind) else {
            continue;
        };
        let at = origins.map(|o| o[i]).unwrap_or_else(|| {
            NSPoint::new(
                20.0 + i as f64 * 23.0,
                (height - b.frame().size.height) / 2.0,
            )
        });
        if b.frame().origin != at {
            b.setFrameOrigin(at);
        }
    }
}

thread_local! {
    /// Light or dark as chosen in Settings; None follows macOS. Main thread only.
    static CHOSEN: Cell<Option<bool>> = const { Cell::new(None) };
}

/// Takes the choice made in Settings. The windows follow with their next `dress`. It is set
/// per window and not for the whole app, which would also change the menu-bar menu.
pub fn set_appearance(dark: Option<bool>) {
    CHOSEN.set(dark);
}

/// The look a window is to have: none of its own follows macOS.
fn chosen_appearance() -> Option<Retained<NSAppearance>> {
    let name = if CHOSEN.get()? {
        ns_string!("NSAppearanceNameDarkAqua")
    } else {
        ns_string!("NSAppearanceNameAqua")
    };
    NSAppearance::appearanceNamed(name)
}

/// Gives `window` the chosen look. Returns the one it had, if that was another. Cheap when
/// nothing changes, so it can run every frame.
pub(super) fn dress(window: &NSWindow) -> Option<Retained<NSAppearance>> {
    let (had, want) = (window.appearance(), chosen_appearance());
    if had.as_ref().map(|a| a.name()) == want.as_ref().map(|a| a.name()) {
        return None;
    }
    window.setAppearance(want.as_deref());
    had
}

/// Gives the system's open and save dialogs the chosen look. Call right after making one.
pub fn dress_dialogs() {
    let Some(mtm) = MainThreadMarker::new() else {
        return;
    };
    for window in NSApplication::sharedApplication(mtm).windows().iter() {
        // NSOpenPanel is one of these too.
        // SAFETY: a plain question about the object's class.
        let dialog: bool = unsafe { msg_send![&*window, isKindOfClass: class!(NSSavePanel)] };
        if dialog {
            dress(&window);
        }
    }
}

/// Whether the app's light windows are to be dark: as chosen in Settings, else as macOS is
/// set. (The main window's own look is set by egui.)
pub fn system_is_dark() -> bool {
    if let Some(dark) = CHOSEN.get() {
        return dark;
    }
    let Some(mtm) = MainThreadMarker::new() else {
        return true;
    };
    let name = NSApplication::sharedApplication(mtm)
        .effectiveAppearance()
        .name();
    name.containsString(ns_string!("Dark"))
}

/// A double click on a free part of the title bar does what the person chose for Mac
/// windows (System Settings, Desktop & Dock): zoom, unless it says otherwise.
pub fn title_bar_double_click(window_view: &EditorWindow) {
    let Some(window) = window_view.view.window() else {
        return;
    };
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

    /// A 1000 x 638 window at (200, 200), its right and bottom edges dragged.
    fn grab(sideways: bool, upright: bool) -> Grab {
        Grab {
            frame: rect(200.0, 200.0, 1000.0, 638.0),
            sideways,
            upright,
            left: false,
            top: false,
        }
    }

    const ROOMY: NSSize = NSSize::new(4000.0, 3000.0);

    fn resized(width: f64, height: f64, grab: Grab, ratio: f64, room: NSSize) -> (f64, f64) {
        let s = keep_shape(NSSize::new(width, height), grab, ratio, room);
        (s.width, s.height)
    }

    #[test]
    fn a_capture_opens_on_the_screen_of_its_middle() {
        use egui::{Rect, pos2, vec2};
        let at = |x, y, w, h| Rect::from_min_size(pos2(x, y), vec2(w, h));
        // The main screen, one to its left and above it.
        let screens = [
            at(0.0, 0.0, 1512.0, 982.0),
            at(-1920.0, -200.0, 1920.0, 1200.0),
        ];
        assert_eq!(
            screen_for(&screens, at(100.0, 100.0, 300.0, 200.0)),
            Some(0)
        );
        assert_eq!(
            screen_for(&screens, at(-1500.0, -150.0, 300.0, 200.0)),
            Some(1)
        );
        // Across both: where the middle is.
        assert_eq!(
            screen_for(&screens, at(-100.0, 100.0, 400.0, 200.0)),
            Some(0)
        );
        assert_eq!(
            screen_for(&screens, at(-300.0, 100.0, 400.0, 200.0)),
            Some(1)
        );
        // A window capture gives only the mouse's place.
        assert_eq!(screen_for(&screens, at(-10.0, 10.0, 0.0, 0.0)), Some(1));
        // The left screen is gone.
        assert_eq!(
            screen_for(&screens[..1], at(-1500.0, 100.0, 300.0, 200.0)),
            None
        );
    }

    #[test]
    fn only_the_video_window_keeps_a_ratio() {
        assert_eq!(ratio_to_keep(false, true, [800.0, 400.0]), None);
        assert_eq!(ratio_to_keep(true, true, [800.0, 400.0]), Some(0.5));
        assert_eq!(ratio_to_keep(true, false, [800.0, 400.0]), None);
    }

    #[test]
    fn a_dragged_side_sets_the_height() {
        assert_eq!(
            resized(1200.0, 638.0, grab(true, false), 0.5, ROOMY),
            (1200.0, 738.0)
        );
    }

    #[test]
    fn a_dragged_top_or_bottom_sets_the_width() {
        assert_eq!(
            resized(1000.0, 738.0, grab(false, true), 0.5, ROOMY),
            (1200.0, 738.0)
        );
    }

    #[test]
    fn a_corner_follows_the_edge_that_moved_further() {
        assert_eq!(
            resized(1010.0, 838.0, grab(true, true), 0.5, ROOMY),
            (1400.0, 838.0)
        );
    }

    #[test]
    fn never_smaller_than_the_bars_need() {
        assert_eq!(
            resized(300.0, 638.0, grab(true, false), 0.5, ROOMY),
            (772.0, 524.0)
        );
    }

    #[test]
    fn never_past_the_room_for_it() {
        // 2316 x 1440: too high for 900 points at any width above (900 - 138) / ratio.
        let ratio = 1440.0 / 2316.0;
        let room = NSSize::new(1512.0, 900.0);
        for g in [grab(true, false), grab(false, true), grab(true, true)] {
            let (w, h) = resized(3000.0, 3000.0, g, ratio, room);
            assert!(w == 1225.0 && (899.0..=900.0).contains(&h), "{w} x {h}");
        }
        // Too wide for the room.
        assert_eq!(
            resized(3000.0, 638.0, grab(true, false), 0.25, room),
            (1512.0, 516.0)
        );
    }

    #[test]
    fn the_room_ends_at_the_screen_seen_from_the_edges_that_stay() {
        let area = rect(0.0, 50.0, 1512.0, 900.0);
        let at = |left, top| {
            let s = room(
                Grab {
                    left,
                    top,
                    ..grab(true, true)
                },
                area,
            );
            (s.width, s.height)
        };
        assert_eq!(at(false, false), (1312.0, 788.0));
        assert_eq!(at(true, false), (1200.0, 788.0));
        assert_eq!(at(false, true), (1312.0, 750.0));
        // Only a side dragged: the top stays.
        let s = room(grab(true, false), area);
        assert_eq!((s.width, s.height), (1312.0, 788.0));
        // Over the edge already: no smaller than it is, no larger than the screen.
        let s = room(
            Grab {
                frame: rect(1000.0, -300.0, 1000.0, 1200.0),
                ..grab(true, true)
            },
            area,
        );
        assert_eq!((s.width, s.height), (1000.0, 900.0));
    }
}
