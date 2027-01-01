//! Opening files and apps, notifications, launch at login, and where logs go.

use block2::{Block, RcBlock};
use objc2::rc::Retained;
use objc2::runtime::{AnyClass, AnyObject, Bool, NSObject};
use objc2::{ClassType, define_class, msg_send};
use objc2_foundation::NSString;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Opens a file or folder with its default app.
pub fn open_path(path: &Path) {
    let _ = Command::new("/usr/bin/open").arg(path).spawn();
}

/// Shows a file in the Finder.
pub fn reveal_path(path: &Path) {
    let _ = Command::new("/usr/bin/open").arg("-R").arg(path).spawn();
}

/// Opens a file in a given app (an app name like "Preview" or the path of an .app).
pub fn open_with(app: &str, path: &Path) {
    let _ = Command::new("/usr/bin/open")
        .arg("-a")
        .arg(app)
        .arg(path)
        .spawn();
}

/// Shows a system notification. Inside DyoSnap.app it comes from DyoSnap itself (its
/// name and icon; macOS asks once whether DyoSnap may send them). A bare binary has no
/// bundle for that and goes through `osascript`, which shows it as Script Editor's.
pub fn notify(title: &str, body: &str) {
    if in_app_bundle() && notify_from_app(title, body) {
        return;
    }
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let script = format!(
        "display notification \"{}\" with title \"DyoSnap\" subtitle \"{}\"",
        esc(body),
        esc(title)
    );
    let _ = Command::new("/usr/bin/osascript")
        .args(["-e", &script])
        .spawn();
}

#[link(name = "UserNotifications", kind = "framework")]
unsafe extern "C" {}

define_class!(
    // Without a delegate macOS shows no banner while DyoSnap is the active app, which
    // it is right after saving in the editor.
    #[unsafe(super(NSObject))]
    #[name = "DyoSnapNotificationDelegate"]
    struct NotifyDelegate;

    impl NotifyDelegate {
        #[unsafe(method(userNotificationCenter:willPresentNotification:withCompletionHandler:))]
        fn will_present(&self, _center: &AnyObject, _note: &AnyObject, handler: &Block<dyn Fn(usize)>) {
            // UNNotificationPresentationOptionList | UNNotificationPresentationOptionBanner
            handler.call(((1 << 3) | (1 << 4),));
        }
    }
);

/// Sends the notification through UNUserNotificationCenter. False if that is not there.
fn notify_from_app(title: &str, body: &str) -> bool {
    static DELEGATE: std::sync::Once = std::sync::Once::new();
    let Some(cls) = AnyClass::get(c"UNUserNotificationCenter") else {
        return false;
    };
    // SAFETY: The class method takes no arguments and returns the center or nil. It needs an app
    // bundle, which the only caller checks.
    let Some(center): Option<Retained<AnyObject>> =
        (unsafe { msg_send![cls, currentNotificationCenter] })
    else {
        return false;
    };
    DELEGATE.call_once(|| {
        // SAFETY: `new` comes from NSObject and returns an instance of the class defined above.
        let delegate: Retained<NotifyDelegate> = unsafe { msg_send![NotifyDelegate::class(), new] };
        // SAFETY: `delegate` implements the delegate method with the signature declared above. The
        // center holds it weakly; it is leaked below, so it never dangles.
        let _: () = unsafe { msg_send![&*center, setDelegate: &*delegate] };
        // The center does not keep the delegate alive.
        std::mem::forget(delegate);
    });
    let (title, body) = (title.to_string(), body.to_string());
    // Ask first (macOS asks the person only once, later this answers at once), then send:
    // so the first notification is not lost while the question is open.
    let send = RcBlock::new(move |granted: Bool, _error: *mut AnyObject| {
        if !granted.as_bool() {
            log::info!(target: "dyosnap", "notifications are not allowed");
            return;
        }
        let (Some(content_cls), Some(request_cls), Some(center_cls)) = (
            AnyClass::get(c"UNMutableNotificationContent"),
            AnyClass::get(c"UNNotificationRequest"),
            AnyClass::get(c"UNUserNotificationCenter"),
        ) else {
            return;
        };
        // SAFETY: The selectors exist on these UserNotifications classes with the argument and
        // return types used here. Strings and objects are alive for each call, trigger and
        // completion handler may be nil, and the API may be used from the queue this block runs on.
        unsafe {
            let content: Retained<AnyObject> = msg_send![content_cls, new];
            let _: () = msg_send![&*content, setTitle: &*NSString::from_str("DyoSnap")];
            let _: () = msg_send![&*content, setSubtitle: &*NSString::from_str(&title)];
            let _: () = msg_send![&*content, setBody: &*NSString::from_str(&body)];
            let id = NSString::from_str(&format!("{:?}", std::time::SystemTime::now()));
            let none: Option<&AnyObject> = None;
            let Some(request): Option<Retained<AnyObject>> = msg_send![request_cls, requestWithIdentifier: &*id, content: &*content, trigger: none]
            else {
                return;
            };
            let Some(center): Option<Retained<AnyObject>> =
                msg_send![center_cls, currentNotificationCenter]
            else {
                return;
            };
            let done: Option<&Block<dyn Fn(*mut AnyObject)>> = None;
            let _: () =
                msg_send![&*center, addNotificationRequest: &*request, withCompletionHandler: done];
        }
    });
    // UNAuthorizationOptionAlert
    // SAFETY: The options are an NSUInteger and the block takes (BOOL, NSError *). The center
    // copies the block, and it owns the strings it captured.
    let _: () = unsafe {
        msg_send![&*center, requestAuthorizationWithOptions: 1usize << 2, completionHandler: &*send]
    };
    true
}

/// Files the Finder asked DyoSnap to open ("Open With", a drop on the app icon), and
/// where they go. Until the menu-bar icon is set up they wait here.
struct Opened {
    waiting: Vec<PathBuf>,
    sink: Option<crate::platform::Sink>,
}

static OPENED: std::sync::Mutex<Opened> = std::sync::Mutex::new(Opened {
    waiting: Vec::new(),
    sink: None,
});

/// From now on, files opened from the Finder go to `sink` like a file chosen under
/// "Recent files"; the ones that came before go there now.
pub fn send_opened_files_to(sink: crate::platform::Sink) {
    let waiting = {
        let Ok(mut o) = OPENED.lock() else { return };
        o.sink = Some(sink.clone());
        std::mem::take(&mut o.waiting)
    };
    for p in waiting {
        sink(format!("recent:{}", p.display()));
    }
}

fn file_opened(path: PathBuf) {
    log::info!(target: "dyosnap", "opened from the Finder: {}", path.display());
    let sink = {
        let Ok(mut o) = OPENED.lock() else { return };
        match o.sink.clone() {
            Some(s) => s,
            None => {
                o.waiting.push(path);
                return;
            }
        }
    };
    sink(format!("recent:{}", path.display()));
}

// Apple Event codes: kCoreEventClass, kAEOpenDocuments, keyDirectObject.
const CORE_EVENT_CLASS: u32 = u32::from_be_bytes(*b"aevt");
const OPEN_DOCUMENTS: u32 = u32::from_be_bytes(*b"odoc");
const DIRECT_OBJECT: u32 = u32::from_be_bytes(*b"----");

define_class!(
    // The Finder opens a file by sending an "open documents" Apple Event. winit leaves it
    // to AppKit, which hands it to NSDocumentController; that knows no document types
    // and answers "DyoSnap cannot open files in the … format". This takes the event over.
    #[unsafe(super(NSObject))]
    #[name = "DyoSnapOpenHandler"]
    struct OpenHandler;

    impl OpenHandler {
        /// AppKit puts its own handlers in place before this; the files the app was
        /// started with arrive right after it.
        #[unsafe(method(willFinishLaunching:))]
        fn will_finish_launching(&self, _note: &AnyObject) {
            let Some(cls) = AnyClass::get(c"NSAppleEventManager") else { return };
            // SAFETY: The class method takes no arguments and returns the shared manager, never
            // nil.
            let manager: Retained<AnyObject> = unsafe { msg_send![cls, sharedAppleEventManager] };
            // SAFETY: `self` implements the selector with two object arguments, and the codes are
            // four-byte integers as declared. The manager does not retain the handler, which
            // `listen_for_opened_files` leaks.
            let _: () = unsafe {
                msg_send![&*manager,
                    setEventHandler: self,
                    andSelector: objc2::sel!(openDocuments:withReplyEvent:),
                    forEventClass: CORE_EVENT_CLASS,
                    andEventID: OPEN_DOCUMENTS]
            };
        }

        #[unsafe(method(openDocuments:withReplyEvent:))]
        fn open_documents(&self, event: &AnyObject, _reply: &AnyObject) {
            let Some(list): Option<Retained<AnyObject>> =
                // SAFETY: `event` is the NSAppleEventDescriptor the manager passes in; the keyword
                // is a four-byte integer and the result may be nil.
                (unsafe { msg_send![event, paramDescriptorForKeyword: DIRECT_OBJECT] })
            else {
                return;
            };
            // DyoSnap shows one file at a time: the first one is opened.
            // SAFETY: `list` is a live descriptor and `numberOfItems` returns an NSInteger.
            let count: isize = unsafe { msg_send![&*list, numberOfItems] };
            let item: Option<Retained<AnyObject>> =
                // SAFETY: Descriptor indices start at 1 and there is at least one item; the result may
                // be nil.
                if count > 0 { unsafe { msg_send![&*list, descriptorAtIndex: 1isize] } } else { Some(list) };
            let Some(item) = item else { return };
            // SAFETY: `item` is a live descriptor; `fileURLValue` returns an NSURL or nil.
            let Some(url): Option<Retained<AnyObject>> = (unsafe { msg_send![&*item, fileURLValue] }) else { return };
            // SAFETY: `url` is a live NSURL; `path` returns an NSString or nil.
            let Some(path): Option<Retained<NSString>> = (unsafe { msg_send![&*url, path] }) else { return };
            file_opened(PathBuf::from(path.to_string()));
        }
    }
);

/// Whether macOS started DyoSnap because the person logged in. The app's login item
/// (`SMAppService`) passes no arguments; the Apple event that started the app says it.
/// Only known while the app starts, so ask from `DyoSnap::new`.
pub fn launched_at_login() -> bool {
    // Apple Event codes: kAEOpenApplication, keyAEPropData, keyAELaunchedAsLogInItem.
    const OPEN_APPLICATION: u32 = u32::from_be_bytes(*b"oapp");
    const PROP_DATA: u32 = u32::from_be_bytes(*b"prdt");
    const AS_LOGIN_ITEM: u32 = u32::from_be_bytes(*b"lgit");
    let Some(cls) = AnyClass::get(c"NSAppleEventManager") else {
        return false;
    };
    // SAFETY: The class method takes no arguments and returns the shared manager, never nil.
    let manager: Retained<AnyObject> = unsafe { msg_send![cls, sharedAppleEventManager] };
    // SAFETY: Takes no arguments; returns the event being handled, or nil.
    let event: Option<Retained<AnyObject>> = unsafe { msg_send![&*manager, currentAppleEvent] };
    let Some(event) = event else { return false };
    // SAFETY: `event` is an NSAppleEventDescriptor; `eventID` returns a four-byte code.
    let id: u32 = unsafe { msg_send![&*event, eventID] };
    if id != OPEN_APPLICATION {
        return false;
    }
    let data: Option<Retained<AnyObject>> =
        // SAFETY: The keyword is a four-byte integer and the result may be nil.
        unsafe { msg_send![&*event, paramDescriptorForKeyword: PROP_DATA] };
    // SAFETY: `data` is a live descriptor; `enumCodeValue` returns a four-byte code.
    data.is_some_and(|d| unsafe {
        let code: u32 = msg_send![&*d, enumCodeValue];
        code == AS_LOGIN_ITEM
    })
}

/// Takes over the Finder's "open documents" event (see `OpenHandler`).
fn listen_for_opened_files() {
    let Some(cls) = AnyClass::get(c"NSNotificationCenter") else {
        return;
    };
    // SAFETY: `new` comes from NSObject and returns an instance of the class defined above.
    let handler: Retained<OpenHandler> = unsafe { msg_send![OpenHandler::class(), new] };
    // SAFETY: The class method takes no arguments and returns the default center, never nil.
    let center: Retained<AnyObject> = unsafe { msg_send![cls, defaultCenter] };
    let name = NSString::from_str("NSApplicationWillFinishLaunchingNotification");
    let none: Option<&AnyObject> = None;
    // SAFETY: `handler` implements the selector with one argument, the name is an NSString and the
    // object may be nil. The center does not retain the observer, which is leaked below.
    let _: () = unsafe {
        msg_send![&*center,
            addObserver: &*handler,
            selector: objc2::sel!(willFinishLaunching:),
            name: &*name,
            object: none]
    };
    // Neither the center nor the event manager keeps the handler alive.
    std::mem::forget(handler);
}

// Words for the interface.
pub const THIS_COMPUTER: &str = "this Mac";
pub const FILE_MANAGER: &str = "Finder";
pub const VIDEO_PLAYER: &str = "QuickTime Player";
pub const SCREEN_PERMISSION_HINT: &str =
    "Allow screen recording in System Settings › Privacy & Security.";
pub const FFMPEG_HINT: &str = "brew install ffmpeg";
/// Image editors offered in the settings: (value stored in the settings, label).
pub const EDITOR_APPS: &[(&str, &str)] = &[("Preview", "Preview"), ("Photos", "Photos")];
pub const DEFAULT_EDITOR: &str = "Preview";
/// Where "Choose…" starts, and the file type it accepts.
pub const EDITOR_DIR: &str = "/Applications";
pub const EDITOR_EXT: &str = "app";

/// The name of an image editor as stored in the settings ("Preview" or a path to an .app).
pub fn editor_label(app: &str) -> String {
    Path::new(app)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or(app)
        .to_string()
}

/// Runs once at start. The app bundle tells the system about DyoSnap.
pub fn prepare() {
    listen_for_opened_files();
}

/// Sets up the app's event loop: a menu-bar app without a Dock icon. With `quiet`
/// (check pictures) the app also starts without taking focus.
pub fn event_loop_hook(quiet: bool) -> eframe::EventLoopBuilderHook {
    Box::new(move |b| {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        // winit would otherwise switch to a regular app with a Dock icon, even with
        // LSUIElement in Info.plist.
        b.with_activation_policy(ActivationPolicy::Accessory);
        if quiet {
            b.with_activate_ignoring_other_apps(false);
        }
    })
}

/// Bold fonts for text annotations, first one found wins.
pub const ANNOTATION_FONTS: &[&str] = &[
    "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
    "/Library/Fonts/Arial Bold.ttf",
    "/System/Library/Fonts/Supplemental/Verdana Bold.ttf",
    "/System/Library/Fonts/Supplemental/Tahoma Bold.ttf",
];

/// Small font with the ⌥ ⌘ ⇧ key symbols, used as a fallback in the interface.
pub const SYMBOL_FONT: &str = "/System/Library/Fonts/Apple Symbols.ttf";
/// The system's variable UI font (San Francisco), read at run time for the editor.
pub const UI_FONT: Option<&str> = Some("/System/Library/Fonts/SFNS.ttf");

/// Where the crash log goes: ~/Library/Logs/DyoSnap.
pub fn log_dir() -> Option<PathBuf> {
    crate::userdirs::home_dir().map(|h| h.join("Library/Logs/DyoSnap"))
}

// ---------------------------------------------------------------- launch at login
// Inside DyoSnap.app this uses SMAppService, so the app shows up in System Settings ›
// General › Login Items. A bare binary (`cargo run`) can't use SMAppService and falls
// back to a LaunchAgent file. Started at login, the app opens in the menu bar only:
// the LaunchAgent passes `--background`, for SMAppService see `launched_at_login`.

#[link(name = "ServiceManagement", kind = "framework")]
unsafe extern "C" {}

fn in_app_bundle() -> bool {
    std::env::current_exe()
        .ok()
        .is_some_and(|p| p.to_string_lossy().contains(".app/Contents/MacOS/"))
}

/// Whether DyoSnap is the active app, the one that gets the keys.
pub fn app_active() -> bool {
    let Some(cls) = AnyClass::get(c"NSApplication") else {
        return true;
    };
    // SAFETY: the shared application and a BOOL property of it, on the main thread.
    unsafe {
        let app: Option<Retained<AnyObject>> = msg_send![cls, sharedApplication];
        app.is_none_or(|app| msg_send![&*app, isActive])
    }
}

/// Seconds since the system started, the clock that events are dated with.
pub fn uptime() -> f64 {
    // SAFETY: the shared process info and a double property of it.
    unsafe {
        let info: Retained<AnyObject> = msg_send![objc2::class!(NSProcessInfo), processInfo];
        msg_send![&*info, systemUptime]
    }
}

/// Whether the last event DyoSnap got happened after `time` (see `uptime`). macOS dates a
/// focus request by that event.
pub fn got_event_since(time: f64) -> bool {
    // SAFETY: the shared application, its current event (may be nil) and a double property
    // of that, on the main thread.
    unsafe {
        let app: Retained<AnyObject> = msg_send![objc2::class!(NSApplication), sharedApplication];
        let event: Option<Retained<AnyObject>> = msg_send![&*app, currentEvent];
        event.is_some_and(|event| {
            let at: f64 = msg_send![&*event, timestamp];
            at > time
        })
    }
}

/// Puts DyoSnap's window whose title starts with `title` in front of all windows, also
/// those of other apps, and makes it the key window. Since macOS 14 a menu-bar app can't
/// take the front with winit's "focus" (the old activation call is ignored).
pub fn raise_window(title: &str) {
    let Some(cls) = AnyClass::get(c"NSApplication") else {
        return;
    };
    // SAFETY: Main thread, as AppKit needs: only the app's own frame code gets here. The selectors
    // match AppKit's types, nil results are handled, `i` is below the array's count and no window
    // is closed in the loop. The title's C string is null checked and used while `t` is alive.
    unsafe {
        let Some(app): Option<Retained<AnyObject>> = msg_send![cls, sharedApplication] else {
            return;
        };
        let _: () = msg_send![&*app, activate];
        let Some(windows): Option<Retained<AnyObject>> = msg_send![&*app, windows] else {
            return;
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
            if s.is_null()
                || !std::ffi::CStr::from_ptr(s)
                    .to_string_lossy()
                    .starts_with(title)
            {
                continue;
            }
            let _: () = msg_send![&*w, orderFrontRegardless];
            let _: () = msg_send![&*w, makeKeyWindow];
        }
    }
}

/// Puts the windows whose title starts with this above the menu bar and the Dock, on every space and
/// over full-screen apps, and makes them cover their whole screen. The area overlay needs
/// that: at the "floating" level the menu bar and the Dock stay on top of it, live and with
/// the normal pointer. Only windows not raised yet are changed, so it can run every frame.
pub fn raise_overlay(title: &str) {
    // NSScreenSaverWindowLevel; the menu bar is at 24, the Dock at 20.
    const LEVEL: isize = 1000;
    // canJoinAllSpaces | stationary | fullScreenAuxiliary
    const BEHAVIOR: usize = (1 << 0) | (1 << 4) | (1 << 8);
    let Some(cls) = AnyClass::get(c"NSApplication") else {
        return;
    };
    // SAFETY: Main thread, as AppKit needs: only the app's own frame code gets here. The selectors
    // match AppKit's types, nil results are handled, `i` is below the array's count and no window
    // is closed in the loop. The title's C string is null checked and used while `t` is alive. The
    // setters get an NSInteger, an NSUInteger, an NSRect and a BOOL, as declared.
    unsafe {
        let Some(app): Option<Retained<AnyObject>> = msg_send![cls, sharedApplication] else {
            return;
        };
        let Some(windows): Option<Retained<AnyObject>> = msg_send![&*app, windows] else {
            return;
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
            if s.is_null()
                || !std::ffi::CStr::from_ptr(s)
                    .to_string_lossy()
                    .starts_with(title)
            {
                continue;
            }
            let level: isize = msg_send![&*w, level];
            if level >= LEVEL {
                continue;
            }
            let _: () = msg_send![&*w, setLevel: LEVEL];
            let _: () = msg_send![&*w, setCollectionBehavior: BEHAVIOR];
            if let Some(screen) = msg_send![&*w, screen] {
                let screen: Retained<AnyObject> = screen;
                let f: objc2_foundation::NSRect = msg_send![&*screen, frame];
                let _: () = msg_send![&*w, setFrame: f, display: true];
            }
            log::info!(target: "dyosnap", "select: overlay raised above the menu bar and the Dock");
        }
    }
}

/// Puts the recording bar (the window with this title) above the Dock and the menu bar, on
/// every space and over full-screen apps: at the "floating" level the Dock covers it. Only a
/// window not raised yet is changed, so it can run every frame.
pub fn raise_recbar(title: &str) {
    // NSPopUpMenuWindowLevel; the Dock is at 20, the menu bar at 24.
    const LEVEL: isize = 101;
    // canJoinAllSpaces | stationary | fullScreenAuxiliary
    const BEHAVIOR: usize = (1 << 0) | (1 << 4) | (1 << 8);
    let Some(cls) = AnyClass::get(c"NSApplication") else {
        return;
    };
    // SAFETY: Main thread, as AppKit needs: only the app's own frame code gets here. The selectors
    // match AppKit's types, nil results are handled, `i` is below the array's count and no window
    // is closed in the loop. The title's C string is null checked and used while `t` is alive. The
    // setters get an NSInteger and an NSUInteger, as declared.
    unsafe {
        let Some(app): Option<Retained<AnyObject>> = msg_send![cls, sharedApplication] else {
            return;
        };
        let Some(windows): Option<Retained<AnyObject>> = msg_send![&*app, windows] else {
            return;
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
            if s.is_null() || std::ffi::CStr::from_ptr(s).to_string_lossy() != title {
                continue;
            }
            let level: isize = msg_send![&*w, level];
            if level >= LEVEL {
                continue;
            }
            let _: () = msg_send![&*w, setLevel: LEVEL];
            let _: () = msg_send![&*w, setCollectionBehavior: BEHAVIOR];
        }
    }
}

/// Puts a bar of the recording frame (the window with this title) exactly at `at` (global
/// points, from the top left), above the menu bar and the Dock. At the "floating" level
/// macOS keeps a window out of both: it moved a bar there into the recorded area. Only what
/// is not right yet is changed, so it can run every frame.
pub fn place_frame_bar(title: &str, at: egui::Rect) {
    // NSPopUpMenuWindowLevel, as the recording bar (see `raise_recbar`).
    const LEVEL: isize = 101;
    let (Some(app_cls), Some(screen_cls)) =
        (AnyClass::get(c"NSApplication"), AnyClass::get(c"NSScreen"))
    else {
        return;
    };
    // SAFETY: Main thread, as AppKit needs: only the app's own frame code gets here. The selectors
    // match AppKit's types, nil results are handled, `i` is below the array's count and no window
    // is closed in the loop. The title's C string is null checked and used while `t` is alive. The
    // setters get an NSInteger, an NSRect and a BOOL, as declared.
    unsafe {
        let Some(app): Option<Retained<AnyObject>> = msg_send![app_cls, sharedApplication] else {
            return;
        };
        let Some(windows): Option<Retained<AnyObject>> = msg_send![&*app, windows] else {
            return;
        };
        let Some(screens): Option<Retained<AnyObject>> = msg_send![screen_cls, screens] else {
            return;
        };
        // AppKit counts y upwards from the bottom of the first (menu bar) screen.
        let Some(first): Option<Retained<AnyObject>> = msg_send![&*screens, firstObject] else {
            return;
        };
        let first: objc2_foundation::NSRect = msg_send![&*first, frame];
        let top = first.origin.y + first.size.height;
        let want = objc2_foundation::NSRect::new(
            objc2_foundation::NSPoint::new(at.min.x.into(), top - f64::from(at.max.y)),
            objc2_foundation::NSSize::new(at.width().into(), at.height().into()),
        );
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
            if s.is_null() || std::ffi::CStr::from_ptr(s).to_string_lossy() != title {
                continue;
            }
            let level: isize = msg_send![&*w, level];
            if level < LEVEL {
                let _: () = msg_send![&*w, setLevel: LEVEL];
            }
            let now: objc2_foundation::NSRect = msg_send![&*w, frame];
            // AppKit rounds to whole points or pixels.
            let off = [
                now.origin.x - want.origin.x,
                now.origin.y - want.origin.y,
                now.size.width - want.size.width,
                now.size.height - want.size.height,
            ];
            if off.iter().any(|d| d.abs() > 1.0) {
                let _: () = msg_send![&*w, setFrame: want, display: true];
            }
        }
    }
}

/// Says that what the windows with exactly this title draw is sRGB, so macOS converts it for
/// the screen. Untagged, the values go to the screen as they are: the frozen picture of the
/// area overlay then has other colours than the live screen (stronger ones on a P3 display),
/// and they jump when the overlay opens or goes. Changed only once, so it can run every frame.
pub fn set_overlay_srgb(title: &str) {
    let (Some(app_cls), Some(space_cls)) = (
        AnyClass::get(c"NSApplication"),
        AnyClass::get(c"NSColorSpace"),
    ) else {
        return;
    };
    // SAFETY: Main thread, as AppKit needs: only the app's own frame code gets here. The selectors
    // match AppKit's types, nil results are handled, `i` is below the array's count and no window
    // is closed in the loop. The title's C string is null checked and used while `t` is alive. The
    // color space is a live NSColorSpace object.
    unsafe {
        let Some(app): Option<Retained<AnyObject>> = msg_send![app_cls, sharedApplication] else {
            return;
        };
        let Some(srgb): Option<Retained<AnyObject>> = msg_send![space_cls, sRGBColorSpace] else {
            return;
        };
        let Some(windows): Option<Retained<AnyObject>> = msg_send![&*app, windows] else {
            return;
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
            if s.is_null() || std::ffi::CStr::from_ptr(s).to_string_lossy() != title {
                continue;
            }
            let now: Option<Retained<AnyObject>> = msg_send![&*w, colorSpace];
            let same: bool = now.is_some_and(|now| msg_send![&*now, isEqual: &*srgb]);
            if !same {
                let _: () = msg_send![&*w, setColorSpace: &*srgb];
            }
        }
    }
}

/// Takes all windows whose title starts with `title` off the screen at once and without an
/// animation, before they are closed (the area overlays, and Settings when a capture starts). The closing alone is not enough: eframe drops a
/// window's graphics surface first, and until the window is gone it shows its plain
/// background, a flash over the whole screen. Only for windows that are closed right after.
pub fn dismiss_overlays(title: &str) {
    // NSWindowAnimationBehaviorNone
    const NO_ANIMATION: isize = 2;
    let Some(cls) = AnyClass::get(c"NSApplication") else {
        return;
    };
    // SAFETY: Main thread, as AppKit needs: only the app's own frame code gets here. The selectors
    // match AppKit's types, nil results are handled, `i` is below the array's count and no window
    // is closed in the loop. The title's C string is null checked and used while `t` is alive. The
    // setters get an NSInteger, a CGFloat and a nil sender, as declared.
    unsafe {
        let Some(app): Option<Retained<AnyObject>> = msg_send![cls, sharedApplication] else {
            return;
        };
        let Some(windows): Option<Retained<AnyObject>> = msg_send![&*app, windows] else {
            return;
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
            if s.is_null()
                || !std::ffi::CStr::from_ptr(s)
                    .to_string_lossy()
                    .starts_with(title)
            {
                continue;
            }
            let visible: Bool = msg_send![&*w, isVisible];
            if !visible.as_bool() {
                continue;
            }
            let _: () = msg_send![&*w, setAnimationBehavior: NO_ANIMATION];
            let _: () = msg_send![&*w, setAlphaValue: 0.0_f64];
            let _: () = msg_send![&*w, orderOut: None::<&AnyObject>];
        }
        // Now, not at the end of this turn of the event loop: the surfaces go before that.
        if let Some(cls) = AnyClass::get(c"CATransaction") {
            let _: () = msg_send![cls, flush];
        }
    }
}

/// Makes the windows with exactly this title invisible (`false`) or visible (`true`): the area
/// overlay opens before its picture is there and must show the live screen until then. With
/// several overlays, each has its own title, so one without a picture does not hide the others. Windows that
/// are as asked already are left alone, so it can run every frame.
pub fn set_overlay_visible(title: &str, visible: bool) {
    let alpha: f64 = if visible { 1.0 } else { 0.0 };
    let Some(cls) = AnyClass::get(c"NSApplication") else {
        return;
    };
    // SAFETY: Main thread, as AppKit needs: only the app's own frame code gets here. The selectors
    // match AppKit's types, nil results are handled, `i` is below the array's count and no window
    // is closed in the loop. The title's C string is null checked and used while `t` is alive.
    // `alphaValue` is a CGFloat, which is f64.
    unsafe {
        let Some(app): Option<Retained<AnyObject>> = msg_send![cls, sharedApplication] else {
            return;
        };
        let Some(windows): Option<Retained<AnyObject>> = msg_send![&*app, windows] else {
            return;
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
            if s.is_null() || std::ffi::CStr::from_ptr(s).to_string_lossy() != title {
                continue;
            }
            let now: f64 = msg_send![&*w, alphaValue];
            if (now - alpha).abs() > 0.01 {
                let _: () = msg_send![&*w, setAlphaValue: alpha];
            }
        }
    }
}

/// Whether a window with exactly this title is on screen. The main window can be shown
/// without the app knowing (macOS restores it); this asks AppKit itself.
pub fn window_visible(title: &str) -> bool {
    let Some(cls) = AnyClass::get(c"NSApplication") else {
        return false;
    };
    // SAFETY: Main thread, as AppKit needs: only the app's own frame code gets here. The selectors
    // match AppKit's types, nil results are handled, `i` is below the array's count and no window
    // is closed in the loop. The title's C string is null checked and used while `t` is alive.
    unsafe {
        let Some(app): Option<Retained<AnyObject>> = msg_send![cls, sharedApplication] else {
            return false;
        };
        let Some(windows): Option<Retained<AnyObject>> = msg_send![&*app, windows] else {
            return false;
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
            if s.is_null() || std::ffi::CStr::from_ptr(s).to_string_lossy() != title {
                continue;
            }
            let visible: Bool = msg_send![&*w, isVisible];
            if visible.as_bool() {
                return true;
            }
        }
    }
    false
}

fn main_app_service() -> Option<Retained<AnyObject>> {
    let cls = AnyClass::get(c"SMAppService")?;
    // SAFETY: The class method takes no arguments and returns the service of this app;
    // ServiceManagement is linked above.
    unsafe { msg_send![cls, mainAppService] }
}

pub fn login_item_enabled() -> bool {
    if in_app_bundle() {
        let Some(svc) = main_app_service() else {
            return false;
        };
        // SAFETY: `svc` is a live SMAppService and `status` returns an NSInteger.
        let status: isize = unsafe { msg_send![&*svc, status] };
        // 1 = enabled, 2 = waiting for approval in System Settings.
        return matches!(status, 1 | 2);
    }
    agent_path().is_some_and(|p| p.is_file())
}

/// Starts DyoSnap (in the menu bar, window hidden) when the person logs in.
pub fn set_login_item(on: bool) {
    if in_app_bundle() {
        // Builds before the app bundle wrote a LaunchAgent file; SMAppService replaces it.
        if let Some(p) = agent_path() {
            let _ = std::fs::remove_file(p);
        }
        let Some(svc) = main_app_service() else {
            return;
        };
        let no_error: *mut *mut AnyObject = std::ptr::null_mut();
        // SAFETY: `svc` is a live SMAppService. Both methods return a BOOL and accept a null error
        // pointer.
        let _ok: bool = unsafe {
            if on {
                msg_send![&*svc, registerAndReturnError: no_error]
            } else {
                msg_send![&*svc, unregisterAndReturnError: no_error]
            }
        };
        return;
    }
    set_launch_agent(on);
}

const AGENT_LABEL: &str = "io.github.pschu13r.dyosnap.login";

fn agent_path() -> Option<PathBuf> {
    crate::userdirs::home_dir().map(|h| {
        h.join("Library/LaunchAgents")
            .join(format!("{AGENT_LABEL}.plist"))
    })
}

fn set_launch_agent(on: bool) {
    let Some(path) = agent_path() else { return };
    if !on {
        let _ = std::fs::remove_file(&path);
        return;
    }
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let exe = exe
        .display()
        .to_string()
        .replace('&', "&amp;")
        .replace('<', "&lt;");
    let plist = format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
    <key>Label</key>
    <string>{AGENT_LABEL}</string>
    <key>ProgramArguments</key>
    <array>
        <string>{exe}</string>
        <string>--background</string>
    </array>
    <key>RunAtLoad</key>
    <true/>
    <key>ProcessType</key>
    <string>Interactive</string>
</dict>
</plist>
"#
    );
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let _ = std::fs::write(&path, plist);
}
