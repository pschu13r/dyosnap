//! Spike: the picture editor's bars as native AppKit views with Liquid Glass, on top of
//! the egui/glow view. The window gets a transparent title bar while a picture is open and
//! goes back to its normal frame when it closes.

use crate::editor::Tool;
use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2::{DefinedClass, MainThreadMarker, MainThreadOnly, define_class, msg_send, sel};
use objc2_app_kit::{
    NSAppearance, NSAppearanceCustomization, NSApplication, NSAutoresizingMaskOptions, NSBezelStyle, NSBox, NSBoxType,
    NSButton, NSCellImagePosition, NSColor, NSEvent, NSFont, NSGlassEffectView, NSImage, NSImageSymbolConfiguration,
    NSTitlePosition, NSView, NSWindow, NSWindowButton, NSWindowStyleMask, NSWindowTitleVisibility,
};
use objc2_foundation::{NSArray, NSObject, NSObjectProtocol, NSPoint, NSRect, NSSize, NSString, ns_string};

/// What a click on a native bar asks for.
#[derive(Clone, Copy, Debug)]
pub enum BarAction {
    Undo,
    Redo,
    Save,
    Copy,
    Tool(Tool),
}

/// The height of the top bar and of the strip below the picture, in points.
pub const TOP_BAR_H: f32 = 60.0;
pub const BOTTOM_STRIP_H: f32 = 64.0;

const CAPSULE_H: f64 = 36.0;
const PILL_H: f64 = 50.0;
const PILL_MARGIN: f64 = 7.0;
const BUTTON_W: f64 = 40.0;
const TEXT_BUTTON_W: f64 = 66.0;

/// Order matters: a button's tag is its index here.
const ACTIONS: [BarAction; 8] = [
    BarAction::Undo,
    BarAction::Redo,
    BarAction::Save,
    BarAction::Copy,
    BarAction::Tool(Tool::Arrow),
    BarAction::Tool(Tool::Rect),
    BarAction::Tool(Tool::Pen),
    BarAction::Tool(Tool::Text),
];
const FIRST_TOOL: usize = 4;

type Sink = Box<dyn Fn(BarAction)>;

define_class!(
    #[unsafe(super(NSObject))]
    #[thread_kind = MainThreadOnly]
    #[name = "DyoSnapBarTarget"]
    #[ivars = Sink]
    struct Target;

    impl Target {
        #[unsafe(method(pressed:))]
        fn pressed(&self, sender: &NSButton) {
            if let Some(a) = ACTIONS.get(sender.tag() as usize) {
                (self.ivars())(*a);
            }
        }
    }

    unsafe impl NSObjectProtocol for Target {}
);

define_class!(
    // The area of a bar. A plain NSView would pass clicks on to its superview, which is
    // the egui view. With `true`, a drag moves the window.
    #[unsafe(super(NSView))]
    #[thread_kind = MainThreadOnly]
    #[name = "DyoSnapBarView"]
    #[ivars = bool]
    struct BarView;

    impl BarView {
        #[unsafe(method(mouseDown:))]
        fn mouse_down(&self, event: &NSEvent) {
            if *self.ivars() && let Some(w) = self.window() {
                w.performWindowDragWithEvent(event);
            }
        }

        #[unsafe(method(mouseUp:))]
        fn mouse_up(&self, _event: &NSEvent) {}

        #[unsafe(method(mouseDragged:))]
        fn mouse_dragged(&self, _event: &NSEvent) {}

        #[unsafe(method(rightMouseDown:))]
        fn right_mouse_down(&self, _event: &NSEvent) {}

        #[unsafe(method(rightMouseUp:))]
        fn right_mouse_up(&self, _event: &NSEvent) {}

        #[unsafe(method(mouseDownCanMoveWindow))]
        fn can_move_window(&self) -> bool {
            false
        }
    }
);

fn rect(x: f64, y: f64, w: f64, h: f64) -> NSRect {
    NSRect::new(NSPoint::new(x, y), NSSize::new(w, h))
}

fn bar_view(mtm: MainThreadMarker, frame: NSRect, drags: bool) -> Retained<BarView> {
    let this = BarView::alloc(mtm).set_ivars(drags);
    unsafe { msg_send![super(this), initWithFrame: frame] }
}

/// A glass capsule of the given size and the view its buttons go into.
fn capsule(mtm: MainThreadMarker, parent: &NSView, frame: NSRect) -> (Retained<NSGlassEffectView>, Retained<NSView>) {
    let glass = NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(mtm), frame);
    glass.setCornerRadius(frame.size.height / 2.0);
    let content = NSView::initWithFrame(NSView::alloc(mtm), rect(0.0, 0.0, frame.size.width, frame.size.height));
    glass.setContentView(Some(&content));
    parent.addSubview(&glass);
    (glass, content)
}

/// The two bars over the egui view, and what to restore when they go.
pub struct EditorBar {
    view: Retained<NSView>,
    top: Retained<BarView>,
    bottom: Retained<NSGlassEffectView>,
    buttons: Vec<Retained<NSButton>>,
    /// The blue circle behind the chosen tool.
    marker: Retained<NSBox>,
    /// Each tool button's symbol, plain and white. A content tint does not reach a
    /// borderless button's symbol here, so the image itself is swapped.
    tool_images: Vec<[Option<Retained<NSImage>>; 2]>,
    /// The window's look from before the bars (egui forces dark).
    appearance: Option<Retained<NSAppearance>>,
    // Buttons hold their target weakly.
    _target: Retained<Target>,
    /// Height of the title bar and origins of the window buttons, as they were.
    title_h: f64,
    title_buttons: [NSPoint; 3],
    shown: bool,
    /// The last (tool, can undo, can redo) put on the buttons.
    state: Option<(Tool, bool, bool)>,
}

const TITLE_BUTTONS: [NSWindowButton; 3] =
    [NSWindowButton::CloseButton, NSWindowButton::MiniaturizeButton, NSWindowButton::ZoomButton];

impl EditorBar {
    /// `ns_view` is the view egui draws into (the window's content view). Returns `None`
    /// off the main thread, without a window, or before macOS 26 (no glass views).
    ///
    /// # Safety
    /// `ns_view` must point to a live NSView.
    pub unsafe fn new(ns_view: std::ptr::NonNull<std::ffi::c_void>, sink: impl Fn(BarAction) + 'static) -> Option<Self> {
        let mtm = MainThreadMarker::new()?;
        objc2::runtime::AnyClass::get(c"NSGlassEffectView")?;
        // SAFETY: see above; winit hands out its content view.
        let view: Retained<NSView> = unsafe { Retained::retain(ns_view.cast::<NSView>().as_ptr())? };
        let window = view.window()?;
        let close = window.standardWindowButton(NSWindowButton::CloseButton)?;
        // SAFETY: the title bar view and its container stay as long as the window.
        let title_h = unsafe { close.superview().and_then(|v| v.superview()) }?.frame().size.height;
        let title_buttons = TITLE_BUTTONS.map(|b| {
            window.standardWindowButton(b).map(|b| b.frame().origin).unwrap_or(NSPoint::new(0.0, 0.0))
        });

        let target = Target::alloc(mtm).set_ivars(Box::new(sink));
        let target: Retained<Target> = unsafe { msg_send![super(target), init] };

        let size = view.bounds().size;
        let mut buttons = Vec::new();
        let mut button = |parent: &NSView, x: f64, w: f64, y: f64, symbol: Option<&str>, title: &str, tip: &str| {
            let b = NSButton::initWithFrame(NSButton::alloc(mtm), rect(x, y, w, CAPSULE_H - 4.0));
            match symbol {
                Some(name) => {
                    let img = NSImage::imageWithSystemSymbolName_accessibilityDescription(
                        &NSString::from_str(name),
                        Some(&NSString::from_str(title)),
                    );
                    b.setImage(img.as_deref());
                    b.setImagePosition(NSCellImagePosition::ImageOnly);
                }
                None => {
                    b.setTitle(&NSString::from_str(title));
                    b.setFont(Some(&NSFont::boldSystemFontOfSize(13.0)));
                }
            }
            // A border only under the pointer: the hover state.
            b.setBezelStyle(NSBezelStyle::AccessoryBarAction);
            b.setShowsBorderOnlyWhileMouseInside(true);
            b.setToolTip(Some(&NSString::from_str(tip)));
            // The keyboard stays with egui.
            b.setRefusesFirstResponder(true);
            b.setTag(buttons.len() as isize);
            // SAFETY: `pressed:` takes the button, and the target lives as long as the bars.
            unsafe {
                b.setTarget(Some(&*target as &AnyObject));
                b.setAction(Some(sel!(pressed:)));
            }
            parent.addSubview(&b);
            buttons.push(b);
        };

        // Top bar: dragging it moves the window.
        let top = bar_view(mtm, rect(0.0, 0.0, size.width, TOP_BAR_H as f64), true);
        // The egui view is flipped: a flexible "max Y" margin keeps the bar at the top.
        top.setAutoresizingMask(NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewMaxYMargin);
        let y = (TOP_BAR_H as f64 - CAPSULE_H) / 2.0;
        let (_, history) = capsule(mtm, &top, rect(92.0, y, 2.0 * BUTTON_W + 6.0, CAPSULE_H));
        button(&history, 3.0, BUTTON_W, 2.0, Some("arrow.uturn.backward"), "Undo", "Undo (⌘Z)");
        button(&history, 3.0 + BUTTON_W, BUTTON_W, 2.0, Some("arrow.uturn.forward"), "Redo", "Redo (⇧⌘Z)");
        for (i, (title, tip)) in [("Save", "Save (⌘S)"), ("Copy", "Copy to the clipboard (⌘C)")].iter().enumerate() {
            let x = size.width - 12.0 - (2 - i) as f64 * (TEXT_BUTTON_W + 6.0) - (1 - i) as f64 * 4.0;
            let (glass, content) = capsule(mtm, &top, rect(x, y, TEXT_BUTTON_W + 6.0, CAPSULE_H));
            glass.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
            button(&content, 3.0, TEXT_BUTTON_W, 2.0, None, title, tip);
        }

        // Tool pill: as wide as its buttons, so clicks beside it reach egui.
        let tools = [
            ("arrow.up.right", "Arrow", Tool::Arrow.tip()),
            ("rectangle", "Rectangle", Tool::Rect.tip()),
            ("pencil", "Pen", Tool::Pen.tip()),
            ("textformat", "Text", Tool::Text.tip()),
        ];
        let pill_w = tools.len() as f64 * (BUTTON_W + 4.0) + 12.0;
        let pill_frame = rect((size.width - pill_w) / 2.0, size.height - PILL_MARGIN - PILL_H, pill_w, PILL_H);
        let holder = bar_view(mtm, rect(0.0, 0.0, pill_w, PILL_H), false);
        let bottom = NSGlassEffectView::initWithFrame(NSGlassEffectView::alloc(mtm), pill_frame);
        bottom.setCornerRadius(PILL_H / 2.0);
        bottom.setContentView(Some(&holder));
        bottom.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewMinXMargin
                | NSAutoresizingMaskOptions::ViewMaxXMargin
                | NSAutoresizingMaskOptions::ViewMinYMargin,
        );
        let marker = NSBox::initWithFrame(NSBox::alloc(mtm), rect(0.0, 7.0, CAPSULE_H, CAPSULE_H));
        marker.setBoxType(NSBoxType::Custom);
        marker.setTitlePosition(NSTitlePosition::NoTitle);
        marker.setBorderWidth(0.0);
        marker.setCornerRadius(CAPSULE_H / 2.0);
        marker.setFillColor(&NSColor::colorWithSRGBRed_green_blue_alpha(47.0 / 255.0, 98.0 / 255.0, 228.0 / 255.0, 1.0));
        holder.addSubview(&marker);
        for (i, (symbol, title, tip)) in tools.iter().enumerate() {
            button(&holder, 8.0 + i as f64 * (BUTTON_W + 4.0), BUTTON_W, 9.0, Some(symbol), title, tip);
        }
        let white = NSImageSymbolConfiguration::configurationWithPaletteColors(&NSArray::from_retained_slice(&[
            NSColor::whiteColor(),
        ]));
        let tool_images = buttons[FIRST_TOOL..]
            .iter()
            .map(|b| {
                let plain = b.image();
                let on = plain.as_ref().and_then(|i| i.imageWithSymbolConfiguration(&white));
                [plain, on]
            })
            .collect();

        Some(Self {
            view,
            top,
            bottom,
            buttons,
            marker,
            tool_images,
            appearance: None,
            _target: target,
            title_h,
            title_buttons,
            shown: false,
            state: None,
        })
    }

    /// Call every frame: shows or removes the bars and keeps the window buttons and the
    /// button states up to date. Cheap when nothing changed.
    pub fn sync(&mut self, open: Option<(Tool, bool, bool)>) {
        let Some(window) = self.view.window() else { return };
        let Some(state) = open else {
            self.hide(&window);
            return;
        };
        if !self.shown {
            self.show(&window);
        }
        // The bars and the title bar follow the system's light or dark. egui sets the
        // window to dark again when it first paints, so this is checked every frame too.
        if let Some(a) = window.appearance() {
            self.appearance = Some(a);
            window.setAppearance(None);
        }
        // AppKit puts them back when it lays out the title bar, so check every frame.
        place_window_buttons(&window, TOP_BAR_H as f64, None);
        if self.state != Some(state) {
            self.state = Some(state);
            let (tool, can_undo, can_redo) = state;
            self.buttons[0].setEnabled(can_undo);
            self.buttons[1].setEnabled(can_redo);
            let chosen = ACTIONS.iter().position(|a| matches!(a, BarAction::Tool(t) if *t == tool));
            self.marker.setHidden(chosen.is_none());
            for (i, b) in self.buttons.iter().enumerate().skip(FIRST_TOOL) {
                let on = chosen == Some(i);
                if on {
                    let f = b.frame();
                    self.marker.setFrameOrigin(NSPoint::new(f.origin.x + (f.size.width - CAPSULE_H) / 2.0, 7.0));
                }
                b.setImage(self.tool_images[i - FIRST_TOOL][usize::from(on)].as_deref());
            }
        }
    }

    fn show(&mut self, window: &NSWindow) {
        self.shown = true;
        window.setStyleMask(window.styleMask() | NSWindowStyleMask::FullSizeContentView);
        window.setTitlebarAppearsTransparent(true);
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        // A new style mask can take the keyboard away from the view (winit does the same).
        window.makeFirstResponder(Some(&self.view));
        let size = self.view.bounds().size;
        self.top.setFrame(rect(0.0, 0.0, size.width, TOP_BAR_H as f64));
        let pill = self.bottom.frame().size.width;
        self.bottom.setFrameOrigin(NSPoint::new((size.width - pill) / 2.0, size.height - PILL_MARGIN - PILL_H));
        self.view.addSubview(&self.top);
        self.view.addSubview(&self.bottom);
    }

    fn hide(&mut self, window: &NSWindow) {
        if !self.shown {
            return;
        }
        self.shown = false;
        self.top.removeFromSuperview();
        self.bottom.removeFromSuperview();
        // The content keeps its size, as it does when the egui bars stay.
        let size = self.view.frame().size;
        window.setStyleMask(window.styleMask() & !NSWindowStyleMask::FullSizeContentView);
        window.setTitlebarAppearsTransparent(false);
        window.setTitleVisibility(NSWindowTitleVisibility::Visible);
        window.setAppearance(self.appearance.take().as_deref());
        window.setContentSize(size);
        window.makeFirstResponder(Some(&self.view));
        place_window_buttons(window, self.title_h, Some(self.title_buttons));
    }

    /// Whether macOS is set to dark. (The window's own look is set by egui.)
    pub fn system_is_dark() -> bool {
        let Some(mtm) = MainThreadMarker::new() else { return true };
        let name = NSApplication::sharedApplication(mtm).effectiveAppearance().name();
        name.containsString(ns_string!("Dark"))
    }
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
