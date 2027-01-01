"""TRAY: the menu bar icon and its menu. KEY: global shortcuts."""
import re
import time

import common
import images
import ui
from cases_cap import window_picker
from cases_rec import REC_KEYS, choose, park, record_button
from framework import AREA, AREA_PIXELS, BACK, GREEN, H, SAND, SNAP_NAME, Stop, W, case
from not_scripted import REASONS

REASONS.update({"TRAY-%02d" % n: "not yet" for n in (4, 5, 6, 7, 8, 13)})
REASONS.update({"KEY-%02d" % n: "not yet" for n in (6, 7, 8, 13)})

ICON = (ui.TRAY_ICON[0] - 17, 3, ui.TRAY_ICON[0] + 15, 23)  # the icon moves a little with the clock
MENU_BAR = (1400, 2, 1850, 25)
SHADOW = 75  # the menu's window is this much larger than the menu on every side
COVER_JS = """ObjC.import('AppKit')
const app = $.NSApplication.sharedApplication
app.setActivationPolicy($.NSApplicationActivationPolicyAccessory)
const win = $.NSWindow.alloc.initWithContentRectStyleMaskBackingDefer(
  $.NSScreen.mainScreen.visibleFrame, $.NSWindowStyleMaskTitled, $.NSBackingStoreBuffered, false)
win.setTitle('DyoE2E cover')
win.setBackgroundColor($.NSColor.colorWithSRGBRedGreenBlueAlpha(30 / 255, 150 / 255, 60 / 255, 1))
win.orderFrontRegardless
app.activateIgnoringOtherApps(true)
app.run
"""


def cover(c):
    """Another app's window over the whole screen, in one colour."""
    c.vm.put(COVER_JS.encode(), "$HOME/dyosnap-e2e/cover.js")
    c.vm.sh('nohup osascript -l JavaScript "$G/cover.js" >/dev/null 2>&1 </dev/null & true')
    c.cleanup(lambda: uncover(c))
    c.wait("covering window", lambda: any(w["title"] == "DyoE2E cover" for w in c.vm.windows()), 15)
    time.sleep(1.5)


def uncover(c):
    c.vm.sh('pkill -f "cover.js"; true')


def other_app(c):
    """TextEdit in front."""
    c.vm.sh('printf "another app" > "$G/other.txt"; open -F -a TextEdit "$G/other.txt"')
    c.cleanup(lambda: c.vm.sh("pkill -x TextEdit; true"))
    c.wait("TextEdit in front", lambda: c.vm.probe("front") == "TextEdit", 15)
    time.sleep(1.5)


# --- menu bar -----------------------------------------------------------------------
def tray_menu(c):
    """The visible part of the open menu bar menu, or None."""
    w = next((w for w in c.windows() if w["layer"] > 0 and w["y"] < 40 and 2 * SHADOW + 40 < w["h"] < 600
              and not w["title"]), None)
    return w and {"x": w["x"] + SHADOW, "y": w["y"] + SHADOW, "w": w["w"] - 2 * SHADOW, "h": w["h"] - 2 * SHADOW}


def open_menu(c, at=ui.TRAY_ICON):
    c.click(*at)
    c.wait("menu bar menu", lambda: tray_menu(c), 10)
    time.sleep(1.5)
    return c.wait("menu bar menu still open", lambda: tray_menu(c), 3)


def close_menu(c):
    c.key("escape")
    c.wait("menu closed", lambda: not tray_menu(c), 8)


def red_dot(c, img=None):
    """Centre of the recording icon in the menu bar, or None."""
    n, box = images.find(img or c.screen(), images.is_red, MENU_BAR)
    return ((box[0] + box[2]) // 2, (box[1] + box[3]) // 2) if n >= 60 else None


def time_text(img, dot):
    """The part of the menu bar right of the recording icon."""
    return img.crop((dot[0] + 11, 4, dot[0] + 62, 24))


def rec_menu_click(c, y):
    dot = c.wait("red icon in the menu bar", lambda: red_dot(c), 10)
    menu = open_menu(c, dot)
    c.click(menu["x"] + 60, y)


def image_size(c, label, want):
    kind = c.clip_kind()
    m = re.fullmatch(r"image (\d+)x(\d+)", kind)
    good = bool(m) and all(abs(int(m.group(i + 1)) - want[i]) <= 3 for i in (0, 1))
    return c.ok("%s: on the clipboard" % label, good, kind)


def close_editor(c):
    c.key("cmd+w")
    c.no_window()


@case("TRAY-01")
def tray01(c):
    c.reset()
    without = c.screen()
    c.launch()
    changed = images.differing(without, c.shot("menu bar"), ICON)
    c.ok("icon in the menu bar", changed > 30, "%d pixels changed with the start" % changed)
    menu = open_menu(c)
    c.shot("menu")
    c.ok("menu with the height of ten entries and three lines", 270 <= menu["h"] <= 340, "%d points" % menu["h"])
    close_menu(c)
    c.eyes("the camera icon is readable (only the backdrop as wallpaper: look at a light and a dark one); entries "
           "Capture Area, Capture Previous Area, Capture Full Screen, Record Video, line, Open Picture…, Open from "
           "Clipboard, Open Latest Image, line, Latest Snaps, Saved Snaps Folder, line, Settings…, Quit, each with "
           "a symbol; keys ⌘4, ⌥⌘6, ⌘3, ⌥⌘0, ⌘, and ⌘Q")


@case("TRAY-02", timeout=360)
def tray02(c):
    c.open()
    for label, row, want, colour in (("Capture Area", "area", AREA_PIXELS, SAND),
                                     ("Capture Full Screen", "full", (2 * W, 2 * H), BACK),
                                     ("Capture Previous Area", "previous", AREA_PIXELS, SAND)):
        c.set_marker()
        painted = c.log_count("frozen picture painted")
        common.tray(c, row)
        if row == "area":
            c.wait("overlay", lambda: c.overlay() and c.log_count("frozen picture painted") > painted, 25)
            time.sleep(1.5)
            c.drag_overlay(*AREA)
        c.wait_window(timeout=30)
        c.wait("picture on the clipboard", c.clip_is_image, 20)
        image_size(c, label, want)
        c.window_editor(colour)  # fails if the editor does not show the picture
        c.ok("%s: opens in the editor" % label, True)
        c.shot(label)
        close_editor(c)


@case("TRAY-03")
def tray03(c):
    c.open()
    common.tray(c, "record")
    c.wait("overlay", c.overlay, 25)
    time.sleep(3)
    park(c)
    img = c.shot("record overlay")
    c.ok("record area overlay with its Record button", bool(record_button(c, img)))
    c.key("escape")
    c.wait("overlay closed", lambda: not c.overlay(), 15)
    time.sleep(2)
    c.ok("Esc closes it, nothing records", not c.recording() and not c.bar() and not c.app_windows())


@case("TRAY-09")
def tray09(c):
    c.open()
    cover(c)
    common.tray(c, "settings")
    c.wait("Settings window", c.settings_window, 15)
    time.sleep(2)
    order = [w["title"] for w in c.vm.windows() if w["layer"] == 0]
    front = next((i for i, t in enumerate(order) if "Settings" in t), None)
    c.ok("Settings opens above the covering window", front is not None and "DyoE2E cover" in order
         and front < order.index("DyoE2E cover"), "front to back: %s" % ", ".join(order[:4]))
    c.shot("Settings over the other window")


@case("TRAY-10")
def tray10(c):
    c.open()
    before = c.screen()
    c.may_quit = True
    common.tray(c, "quit")
    c.wait("DyoSnap gone", lambda: not c.running(), 15)
    time.sleep(2)
    after = c.shot("after Quit")
    changed = images.differing(before, after, ICON)
    c.ok("icon gone", changed > 30, "%d pixels changed" % changed)
    c.ok("no dyosnap process", c.vm.sh("pgrep -x dyosnap; true") == "")
    c.key("cmd+4", "cmd+3", "alt+cmd+6")
    time.sleep(5)
    c.ok("shortcuts do nothing", not c.windows() and not c.running())
    c.eq("clipboard", c.clip_kind(), "marker")


@case("TRAY-11")
def tray11(c):
    c.open({"keys": REC_KEYS})
    c.start_recording()
    time.sleep(2)
    img = c.shot("recording")
    dot = red_dot(c, img)
    if not dot:
        raise Stop("no red icon in the menu bar")
    full = images.load(c.vm.screenshot())
    x, y = dot
    white = images.find(full, lambda r, g, b: r > 215 and g > 215 and b > 215,
                        (2 * (x - 8), 2 * (y - 8), 2 * (x + 8), 2 * (y + 8)))[0]
    c.ok("red dot with a white ring", white >= 40, "%d white pixels in the dot" % white)
    first = time_text(img, dot)
    time.sleep(10)
    later = c.shot("10 s later")
    dot = red_dot(c, later) or dot
    changed = images.differing(first, time_text(later, dot))
    c.ok("the text beside the icon changes", changed > 5, "%d pixels" % changed)
    menu = open_menu(c, dot)
    c.shot("menu while recording")
    c.ok("menu of three entries", 60 <= menu["h"] <= 120, "%d points high" % menu["h"])
    close_menu(c)
    c.stop_recording()
    c.eyes("the time starts at 00:00 and counts up; the menu has only Stop Recording, Pause Recording and Cancel "
           "Recording, shows the set Stop and Pause keys and no ⌘3")


@case("TRAY-12")
def tray12(c):
    c.open()
    c.start_recording()
    time.sleep(3)
    rec_menu_click(c, 72)  # Pause Recording
    c.wait("recorder paused", lambda: not c.recording(), 15)
    time.sleep(2)
    one = c.shot("paused")
    time.sleep(5)
    two = c.screen()
    d1, d2 = red_dot(c, one), red_dot(c, two)
    if not d1 or not d2:
        raise Stop("no red icon in the menu bar while paused")
    changed = images.differing(time_text(one, d1), time_text(two, d2))
    c.ok("paused: the time stands still", changed < 5, "%d pixels changed in 5 s" % changed)
    menu = open_menu(c, d2)
    c.shot("menu while paused")
    c.click(menu["x"] + 60, 72)  # Resume Recording
    c.wait("recorder resumed", c.recording, 20)
    time.sleep(2)
    a = c.screen()
    time.sleep(3)
    b = c.screen()
    da, db = red_dot(c, a), red_dot(c, b)
    changed = images.differing(time_text(a, da), time_text(b, db)) if da and db else 0
    c.ok("after Resume it counts on", changed > 5, "%d pixels changed" % changed)
    rec_menu_click(c, 48)  # Stop Recording
    c.after_recording()
    c.ok("Stop opens the video window", c.is_video_window(c.app_window()))
    c.ok("no red icon left", not red_dot(c))
    c.shot("video window and menu bar")
    c.eyes("❚❚ before the time while paused, the entry reads Resume Recording; the camera icon is back")


@case("KEY-01")
def key01(c):
    c.open()
    other_app(c)
    button = lambda img: images.find(img, images.is_red, (790, 575, 915, 625))[0] > 600
    for combo, name, record in (("cmd+4", "screenshot", False), ("cmd+3", "record", True)):
        c.open_overlay(combo)
        park(c)
        img = c.shot("%s overlay" % name)
        c.ok("%s opens the %s overlay" % (combo, name), c.overlay() is not None and button(img) == record)
        c.key("escape")
        c.wait("overlay closed", lambda: not c.overlay(), 15)
        time.sleep(1.5)


@case("KEY-02", timeout=300)
def key02(c):
    c.open()
    c.set_marker()
    c.key("alt+cmd+6")
    c.wait_window(timeout=30)
    c.wait("picture on the clipboard", c.clip_is_image, 20)
    image_size(c, "⌥⌘6 takes the screen", (2 * W, 2 * H))
    close_editor(c)
    cover(c)  # so the timed picture differs from the first one
    c.set_marker()
    start = time.time()
    c.key("cmd+2")
    time.sleep(max(0, 3.5 - (time.time() - start)))
    c.eq("⌘2: clipboard before the 5 s are over", c.clip_kind(), "marker")
    c.wait("timed picture", c.clip_is_image, 25)
    took = time.time() - start
    c.ok("⌘2 takes it after 5 s", 5 <= took <= 14, "%.1f s" % took)
    share = images.share(c.clip(), GREEN, tol=12)
    c.ok("it shows what was on screen then", share > 0.5, "%.0f%% window colour" % (100 * share))
    c.wait_window()
    close_editor(c)
    uncover(c)
    c.key("alt+cmd+0")
    c.window_editor(GREEN, "Open Latest Image")
    c.ok("⌥⌘0 opens the latest picture", True)
    c.shot("latest picture")


# --- shortcuts in Settings -------------------------------------------------------------
def settings_tab(c, tab_x):
    """Settings window on the tab at this offset."""
    common.tray(c, "settings")
    win = c.wait("Settings window", c.settings_window, 15)
    time.sleep(2)
    choose(c, win["x"] + tab_x, win["y"] + 78)
    return c.settings_window()


def scroll_end(c, win):
    c.input("move", win["x"] + 240, win["y"] + 420, "wait", 1, "scroll", -3000, 0, "wait", 1, "scroll", -3000, 0)
    time.sleep(2)


def close_settings(c):
    c.key("cmd+w")
    c.wait("Settings closed", lambda: not c.settings_window(), 10)


def record_keys(c, win, from_bottom, action, mods, key):
    """Click the keys of a shortcut row and press new ones."""
    x, y = win["x"] + 420, win["y"] + win["h"] - from_bottom
    choose(c, x, y)
    img = c.shot("recording the keys")
    blue = images.find(img, lambda r, g, b: b > 190 and r < 110, (x - 80, y - 15, x + 25, y + 15))[0]
    c.ok("the row waits for keys", blue > 300, "%d blue pixels" % blue)
    words = []  # no waits: keys that arrive in one frame must not get lost
    for m in mods:
        words += ["keydown", m]
    words += ["key", key]
    for m in reversed(mods):
        words += ["keyup", m]
    c.cleanup(lambda: c.input(*[w for m in mods for w in ("keyup", m)]))
    want = {"cmd": False, "alt": "alt" in mods, "ctrl": "ctrl" in mods, "shift": False}

    def saved():
        got = (c.settings().get("keys") or {}).get(action)
        return got and all(got.get(k) == v for k, v in want.items()) and got["code"]

    # The row still waits after a lost key, so the same keys are sent again.
    c.act_until(lambda: c.input(*words), saved, 5)
    code = saved()
    c.ok("keys saved", code == ("Digit%s" % key if key.isdigit() else "Key%s" % key.upper()), code)
    time.sleep(1.5)
    c.shot("row with the new keys")


@case("KEY-04", timeout=420)
def key04(c):
    c.open()
    win = settings_tab(c, 190)
    scroll_end(c, win)
    record_keys(c, win, 140, "window", ("ctrl", "alt"), "w")
    close_settings(c)
    for label in ("in another app", "after a restart"):
        if label == "after a restart":
            c.restart()
        other_app(c)
        window_picker(c)
        c.ok("starts window capture %s" % label, c.vm.sh("pgrep -x screencapture; true") != "")
        c.shot("window capture %s" % label)
        c.key("escape")
        c.wait("picker gone", lambda: not c.vm.sh("pgrep -x screencapture; true"), 15)
    win = settings_tab(c, 190)
    scroll_end(c, win)
    c.shot("Settings after the restart")
    c.eyes("the row reads 'Press keys…' while recording, then ⌃⌥W (also after the restart)")


@case("KEY-10", timeout=420)
def key10(c):
    c.open()
    work = "$HOME/dyosnap-e2e/files/Work"
    c.vm.sh('rm -rf "$G/files/Work"; mkdir -p "$G/files/Work"')
    c.cleanup(lambda: c.vm.sh('rm -rf "$G/files/Work"'))
    win = settings_tab(c, 190)
    choose(c, win["x"] + 401, win["y"] + 387)  # Add folder
    common.panel_open(c, work)
    dirs = c.wait("folder in settings.json", lambda: c.settings().get("extra_dirs"), 10)
    c.ok("folder Work added", dirs[0]["path"].endswith("/Work"), c.short(dirs[0]["path"]))
    win = c.wait("Settings window", c.settings_window, 10)
    time.sleep(1.5)
    scroll_end(c, win)
    record_keys(c, win, 61, "folder%d" % dirs[0]["id"], ("ctrl", "alt"), "1")  # the last row: To Work
    close_settings(c)
    other_app(c)
    c.set_marker()
    painted = c.log_count("frozen picture painted")
    if not c.act_until(lambda: c.key("ctrl+alt+1"),
                       lambda: c.overlay() and c.log_count("frozen picture painted") > painted, 12):
        raise Stop("the shortcut does not open the overlay")
    time.sleep(1.5)
    c.drag_overlay(*AREA)
    path = c.wait_file(work, SNAP_NAME + r"\.png", 20)
    c.ok("Work contains the picture", True, path.rsplit("/", 1)[-1])
    c.wait("picture on the clipboard", c.clip_is_image, 15)
    image_size(c, "capture to Work", AREA_PIXELS)
    time.sleep(4)
    c.ok("no editor opens", not c.app_windows(), "%d windows" % len(c.app_windows()))
    c.shot("after the capture")
    if "notifications are not allowed" in c.app_log():
        c.note("the VM does not allow notifications (app log)")
    c.eyes("a notification 'Saved' with the path")


@case("TRAY-20", timeout=300)
def tray20(c):
    c.open()
    c.capture()
    close_editor(c)  # the picture is the latest one
    pid = c.vm.sh("pgrep -x dyosnap")
    common.tray(c, "settings")
    c.wait("Settings window", c.settings_window, 15)
    time.sleep(1.5)
    common.tray(c, "latest")
    c.window_editor(SAND, "editor next to Settings")
    c.shot("editor with Settings")
    c.eq("same process after the editor", c.vm.sh("pgrep -x dyosnap"), pid)
    for _ in range(3):  # the editor, then Settings: whichever window is in front
        if c.app_windows():
            c.key("cmd+w")
            time.sleep(1)
    c.no_window()
    common.tray(c, "settings")
    c.wait("Settings window", c.settings_window, 15)
    time.sleep(1.5)
    common.tray(c, "open_picture")
    common.panel_open(c, common.test_file("clip.mp4"))
    win = c.wait_window("video window", 30)
    c.ok("the video window opens", c.is_video_window(win))
    c.shot("video window")
    c.eq("same process after the video", c.vm.sh("pgrep -x dyosnap"), pid)
    common.open_settings(c, "about")
    c.ok("Settings stays usable", c.settings_window() is not None)
