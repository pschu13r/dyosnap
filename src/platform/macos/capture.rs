//! Screenshots through macOS's own `screencapture` tool.
//! It runs as a short-lived child process, so the app itself stays small and idle.

use crate::platform::{CaptureKind, Display, temp_file};
use egui::{Pos2, Rect, vec2};
use std::path::PathBuf;
use std::process::{Child, Command};
use std::sync::Mutex;
use std::time::Duration;

/// The area of the last "Capture Area", in global points, for "Capture Previous Area".
static LAST_AREA: Mutex<Option<Rect>> = Mutex::new(None);

/// What the last `run_capture` took, in global points (see `taken_area`).
static TAKEN: Mutex<Option<Rect>> = Mutex::new(None);

/// The area or screen the last `run_capture` took, once. None for a window.
pub fn taken_area() -> Option<Rect> {
    TAKEN.lock().ok().and_then(|mut a| a.take())
}

/// The `screencapture` that runs now, to stop it from another thread (`cancel_capture`).
static RUNNING: Mutex<Option<u32>> = Mutex::new(None);

/// Stops the running `screencapture` (the crosshair goes away, no picture is made).
/// Does nothing if none runs.
pub fn cancel_capture() {
    let pid = RUNNING.lock().ok().and_then(|mut p| p.take());
    if let Some(pid) = pid {
        let _ = Command::new("/bin/kill")
            .args(["-INT", &pid.to_string()])
            .status();
    }
}

/// Shows the arrow again. `screencapture` and DyoSnap's own selection overlay leave their
/// crosshair behind over the desktop, which sets no cursor of its own, until the mouse
/// reaches a window. DyoSnap is not the active app then, and macOS ignores the cursor of
/// an app in the background unless its connection has "SetsCursorInBackground" (private,
/// looked up at run time: if it is gone, nothing happens). Main thread only. Does nothing
/// while a `screencapture` runs, so a new crosshair stays.
pub fn reset_cursor() {
    use objc2::msg_send;
    use objc2::runtime::{AnyClass, AnyObject};
    use std::ffi::c_void;
    use std::sync::Once;
    if RUNNING.lock().is_ok_and(|p| p.is_some()) {
        return;
    }
    static ALLOW: Once = Once::new();
    ALLOW.call_once(|| {
        type DefaultConnection = unsafe extern "C" fn() -> i32;
        type SetProperty = unsafe extern "C" fn(i32, i32, *const c_void, *const c_void) -> i32;
        unsafe extern "C" {
            static kCFBooleanTrue: *const c_void;
        }
        // SAFETY: dlsym with a NUL-terminated name; the pointers are only called when found,
        // with the signatures these CoreGraphics (SkyLight) functions have.
        unsafe {
            let conn = libc::dlsym(libc::RTLD_DEFAULT, c"_CGSDefaultConnection".as_ptr());
            let set = libc::dlsym(libc::RTLD_DEFAULT, c"CGSSetConnectionProperty".as_ptr());
            if conn.is_null() || set.is_null() {
                log::info!("cursor: SetsCursorInBackground not available");
                return;
            }
            let conn: DefaultConnection = std::mem::transmute(conn);
            let set: SetProperty = std::mem::transmute(set);
            let key = objc2_foundation::NSString::from_str("SetsCursorInBackground");
            let c = conn();
            let err = set(
                c,
                c,
                objc2::rc::Retained::as_ptr(&key) as *const c_void,
                kCFBooleanTrue,
            );
            log::info!("cursor: SetsCursorInBackground -> {err}");
        }
    });
    let Some(cls) = AnyClass::get(c"NSCursor") else {
        return;
    };
    // SAFETY: +[NSCursor arrowCursor] returns a shared cursor; -set takes no arguments.
    unsafe {
        let arrow: *mut AnyObject = msg_send![cls, arrowCursor];
        if !arrow.is_null() {
            let _: () = msg_send![arrow, set];
        }
    }
}

fn register(child: &Child) {
    *RUNNING.lock().unwrap_or_else(|e| e.into_inner()) = Some(child.id());
}

/// Forgets the pid, unless a newer capture has registered its own already.
fn forget(child: &Child) {
    if let Ok(mut p) = RUNNING.lock()
        && *p == Some(child.id())
    {
        *p = None;
    }
}

/// Runs the capture and blocks until it is done. Returns the image file,
/// or None if the person cancelled (pressed Esc) or capture failed.
pub fn run_capture(kind: CaptureKind, sound: bool) -> Option<PathBuf> {
    let out = temp_file("shot", "png");
    let mut cmd = Command::new("/usr/sbin/screencapture");
    if !sound {
        cmd.arg("-x"); // no shutter sound
    }
    let previous = match kind {
        CaptureKind::Previous => LAST_AREA.lock().ok().and_then(|a| *a),
        _ => None,
    };
    let choose_area =
        matches!(kind, CaptureKind::Area) || (kind == CaptureKind::Previous && previous.is_none());
    let mut taken = previous;
    match kind {
        CaptureKind::Area | CaptureKind::Previous => match previous {
            Some(r) => {
                let (x, y) = (r.min.x.round() as i64, r.min.y.round() as i64);
                let (w, h) = (r.width().round() as i64, r.height().round() as i64);
                cmd.args(["-R", &format!("{x},{y},{w},{h}")]);
            }
            None => {
                cmd.arg("-i");
            }
        },
        CaptureKind::Window => {
            cmd.args(["-i", "-w"]);
        }
        CaptureKind::FullScreen | CaptureKind::Timed(_) => {
            let screen = mouse_screen();
            taken = super::displays().get(screen - 1).map(|d| d.bounds);
            cmd.args(["-D", &screen.to_string()]);
            if let CaptureKind::Timed(s) = kind {
                cmd.args(["-T", &s.to_string()]);
            }
        }
    }
    cmd.arg(&out);
    let ok = if choose_area {
        let Ok(child) = cmd.spawn() else { return None };
        register(&child);
        let (ok, drag) = wait_watching_mouse(child);
        if ok && out.exists() {
            taken = remember_area(drag, &out);
        }
        ok
    } else {
        match cmd.spawn() {
            Ok(mut child) => {
                register(&child);
                let ok = child.wait().map(|s| s.success()).unwrap_or(false);
                forget(&child);
                ok
            }
            Err(_) => false,
        }
    };
    if !(ok && out.exists()) {
        return None;
    }
    if let Ok(mut a) = TAKEN.lock() {
        *a = taken;
    }
    Some(out)
}

/// The screen under the mouse as `screencapture -D` counts it: 1 is the main screen, then
/// the others in the order CoreGraphics lists them (the order of `displays()`).
fn mouse_screen() -> usize {
    let displays = super::displays();
    super::mouse_position().map_or(0, |m| crate::platform::display_index_at(&displays, m)) + 1
}

/// Waits for `screencapture -i` and follows the mouse meanwhile: `screencapture` does not
/// say which area was chosen, but the drag does. Returns where the drag started and ended.
fn wait_watching_mouse(mut child: Child) -> (bool, Option<(Pos2, Pos2)>) {
    let (mut start, mut end, mut was_down) = (None, None, false);
    let status = loop {
        match child.try_wait() {
            Ok(Some(s)) => break Some(s),
            Ok(None) => {}
            Err(_) => break None,
        }
        let down = super::left_button_down();
        let p = super::mouse_position();
        if down && !was_down {
            start = p;
            end = None;
        } else if !down && was_down {
            end = p;
        }
        was_down = down;
        std::thread::sleep(Duration::from_millis(5));
    };
    forget(&child);
    let ok = status.is_some_and(|s| s.success());
    // The capture can end before the release was seen: then the mouse is where it ended.
    let end = end.or_else(super::mouse_position);
    (ok, start.zip(end))
}

fn remember_area(drag: Option<(Pos2, Pos2)>, file: &std::path::Path) -> Option<Rect> {
    let Some((start, end)) = drag else {
        log::info!("area capture: no drag seen");
        return None;
    };
    let Ok((w, h)) = image::image_dimensions(file) else {
        return None;
    };
    let displays = super::displays();
    let area = area_from_drag(start, end, (w, h), &displays);
    log::info!("area capture: drag {start:?} to {end:?}, picture {w}x{h}, area {area:?}");
    if let (Some(a), Ok(mut last)) = (area, LAST_AREA.lock()) {
        *last = Some(a);
    }
    area
}

/// The chosen area in global points. The picture gives the exact size; the corner where
/// the drag ended gives the place (with Space the area can be moved while choosing, so
/// the start is only used for the direction). A click without a drag picked a window:
/// that is no area to repeat.
fn area_from_drag(start: Pos2, end: Pos2, px: (u32, u32), displays: &[Display]) -> Option<Rect> {
    let d = end - start;
    if d.x.abs() < 3.0 || d.y.abs() < 3.0 {
        return None;
    }
    let scale = displays
        .get(crate::platform::display_index_at(displays, end))
        .map(|s| s.scale.max(1.0))
        .unwrap_or(1.0);
    let size = vec2(px.0 as f32 / scale, px.1 as f32 / scale);
    let other = end - vec2(size.x * d.x.signum(), size.y * d.y.signum());
    let r = Rect::from_two_pos(other, end);
    (r.width() >= 1.0 && r.height() >= 1.0).then_some(r)
}

/// Takes one silent picture of every screen (main screen first), to choose the record
/// area on. BMP, not PNG: it is faster to write and
/// needs no inflate when loaded. `cursor` is for systems that share the screen first (Linux).
pub fn capture_all_screens(count: usize, _cursor: bool) -> Vec<PathBuf> {
    let files: Vec<PathBuf> = (0..count.max(1))
        .map(|i| temp_file(&format!("screen{i}"), "bmp"))
        .collect();
    let ok = Command::new("/usr/sbin/screencapture")
        .args(["-x", "-t", "bmp"])
        .args(&files)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if !ok {
        return Vec::new();
    }
    files.into_iter().filter(|f| f.exists()).collect()
}

/// Takes one silent picture of the screen `index` (as in `displays()`), without the mouse
/// pointer: the area of a screenshot is chosen on it. `screencapture -D` counts the screens
/// from 1, the main screen first, which is the order of `displays()`. BMP, as above.
pub fn capture_screen(index: usize) -> Vec<PathBuf> {
    let file = temp_file("screen", "bmp");
    let ok = Command::new("/usr/sbin/screencapture")
        .args(["-x", "-t", "bmp", "-D", &(index + 1).to_string()])
        .arg(&file)
        .status()
        .map(|s| s.success())
        .unwrap_or(false);
    if ok && file.exists() {
        vec![file]
    } else {
        Vec::new()
    }
}

/// Remembers an area chosen in DyoSnap's own overlay (global points), for "Capture Previous Area".
pub fn set_last_area(r: Rect) {
    if let Ok(mut last) = LAST_AREA.lock() {
        *last = Some(r);
    }
}

/// Whether "Capture Previous Area" has an area to repeat.
pub fn last_area_known() -> bool {
    LAST_AREA.lock().is_ok_and(|a| a.is_some())
}

/// Plays the screenshot sound of macOS, as `screencapture` does. It plays in its own process
/// and is not waited for. Silent if the file is missing.
pub fn play_capture_sound() {
    const DIR: &str =
        "/System/Library/Components/CoreAudio.component/Contents/SharedSupport/SystemSounds/system";
    let file = ["Screen Capture.aif", "Shutter.aif"]
        .iter()
        .map(|f| std::path::Path::new(DIR).join(f))
        .find(|p| p.is_file());
    let Some(file) = file else { return };
    if let Ok(mut child) = Command::new("/usr/bin/afplay")
        .arg(file)
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .spawn()
    {
        // Reap it, so no zombie stays behind.
        std::thread::spawn(move || {
            let _ = child.wait();
        });
    }
}

/// Whether captures that don't ask first (full screen, timed) may run. macOS asks by
/// itself when needed, so DyoSnap does not have to.
pub fn screenshot_allowed() -> bool {
    true
}

/// Asks for that permission. Nothing to do on macOS.
pub fn ask_screenshot_permission() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui::pos2;

    fn retina() -> Vec<Display> {
        vec![Display {
            bounds: Rect::from_min_size(pos2(0.0, 0.0), vec2(1512.0, 982.0)),
            scale: 2.0,
        }]
    }

    #[test]
    fn area_from_a_drag_in_any_direction() {
        let d = retina();
        let want = Rect::from_min_max(pos2(100.0, 200.0), pos2(400.0, 350.0));
        // Down-right, up-left, and one where Space moved the area on the way.
        assert_eq!(
            area_from_drag(pos2(100.0, 200.0), pos2(400.0, 350.0), (600, 300), &d),
            Some(want)
        );
        assert_eq!(
            area_from_drag(pos2(400.0, 350.0), pos2(100.0, 200.0), (600, 300), &d),
            Some(want)
        );
        assert_eq!(
            area_from_drag(pos2(50.0, 50.0), pos2(400.0, 350.0), (600, 300), &d),
            Some(want)
        );
    }

    /// Needs a screen and the permission to capture it: run with `--ignored`. Checks that the
    /// BMP of `screencapture` loads like the PNG of the same screen (colours, alpha, not flipped). Two captures differ a little (menu bar blur, clock), so the colours may be off by some.
    #[test]
    #[ignore]
    fn bmp_matches_png() {
        let dir = std::env::temp_dir();
        let (bmp, png) = (dir.join("dyosnap-test.bmp"), dir.join("dyosnap-test.png"));
        for (t, f) in [("bmp", &bmp), ("png", &png)] {
            let ok = Command::new("/usr/sbin/screencapture")
                .args(["-x", "-t", t, "-D", "1"])
                .arg(f)
                .status()
                .unwrap()
                .success();
            assert!(ok);
        }
        let (a, b) = (
            image::open(&bmp).unwrap().to_rgba8(),
            image::open(&png).unwrap().to_rgba8(),
        );
        let _ = (std::fs::remove_file(&bmp), std::fs::remove_file(&png));
        assert_eq!(a.dimensions(), b.dimensions());
        let (w, h) = a.dimensions();
        let mut far = 0;
        for (x, y) in [
            (0, 0),
            (w - 1, 0),
            (0, h - 1),
            (w - 1, h - 1),
            (w / 2, h / 2),
            (w / 4, h / 3),
            (w / 3, h * 3 / 4),
        ] {
            let (p, q) = (a.get_pixel(x, y).0, b.get_pixel(x, y).0);
            println!("{x},{y}: bmp {p:?} png {q:?}");
            assert_eq!(p[3], 255);
            far += p[..3]
                .iter()
                .zip(&q[..3])
                .filter(|(m, n)| m.abs_diff(**n) > 40)
                .count();
        }
        assert_eq!(far, 0, "colours differ");
    }

    #[test]
    fn a_click_is_no_area() {
        assert_eq!(
            area_from_drag(
                pos2(100.0, 200.0),
                pos2(101.0, 200.0),
                (800, 600),
                &retina()
            ),
            None
        );
    }
}
