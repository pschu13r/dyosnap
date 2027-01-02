"""PREF: the Settings window. Preconditions are written to settings.json, the controls under
test are clicked (positions in ui.PREFS)."""
import re
import time

import common
import images
import ui
from cases_rec import record_button
from common import (blue, close_settings, open_settings, press, scroll_settings, switch_on)
from framework import CONFIG, FILES, MOVIES, SAND, SAVE, SNAP_NAME, Stop, case

SNAP_JPG = SNAP_NAME + r"\.jpg"
AREA_KEY = {"cmd": False, "alt": True, "ctrl": True, "shift": False, "code": "KeyK"}


def bounds(win):
    return (win["x"], win["y"], win["w"], win["h"])


def check_switches(c, win, states):
    for name, want in states:
        c.eq("switch %s on" % name, switch_on(c, win, name), want)


def tab_selected(c, win, name):
    """The chosen tab has a blue icon and name."""
    x, y = common.prefs(win, name)
    n = images.find(c.screen(), lambda r, g, b: b - r > 60, (x - 45, y - 27, x + 45, y + 27))[0]
    return n > 30


def level(c, rect):
    return images.brightness(c.screen(), rect)


def check_level(c, label, rect, dark):
    value = level(c, rect)
    return c.ok("%s %s" % (label, "dark" if dark else "light"), value < 90 if dark else value > 180,
                "%.0f" % value)


def settings_margin(win):
    return (win["x"] + 6, win["y"] + 140, win["x"] + 18, win["y"] + 600)


def margin(win):
    """A strip of plain window colour at the left edge of the start or editor window."""
    return (win["x"] + 4, win["y"] + 80, win["x"] + 36, win["y"] + win["h"] - 80)


def set_appearance(c, win, mode):
    press(c, win, "appearance", 1.5)
    press(c, win, "appearance_" + mode.lower(), 2)
    c.wait("appearance " + mode, lambda: c.settings().get("appearance", "System") == mode, 8)


def record(c, seconds):
    c.start_recording()
    c.pause(seconds)
    return c.stop_recording()


def save_video(c, folder=MOVIES):
    c.key("cmd+s")
    return c.wait_file(folder, r".*\.mp4", 40)


@case("PREF-01", timeout=300)
def pref01(c):
    common.open_start(c)
    c.key("cmd+,")
    win = c.wait("Settings window", c.settings_window, 15)
    time.sleep(2)
    c.ok("Command-comma opens Settings", True)
    first = bounds(win)
    c.eq("size", "%dx%d" % (win["w"], win["h"]), "%dx%d" % ui.PREFS_SIZE)
    img = c.shot("General")
    close, minimize, zoom = (img.pixel(*common.prefs(win, n)) for n in ("close", "minimize", "zoom"))
    c.ok("close button red", close[0] > 200 and close[1] < 130, str(close))
    c.ok("yellow and green buttons grey", all(max(p) - min(p) < 30 for p in (minimize, zoom)),
         "%s %s" % (minimize, zoom))
    for label, x, y, dx, dy in (("right", win["w"] - 1, 320, 120, 0), ("bottom", 240, win["h"] - 1, 0, 80)):
        x, y = win["x"] + x, win["y"] + y
        c.drag(x, y, x + dx, y + dy)
        time.sleep(1.5)
        c.eq("after dragging the %s edge" % label, bounds(c.settings_window()), first)
    for name in ("minimize", "zoom"):
        press(c, win, name, 1.5)
        now = c.settings_window()
        c.ok("%s button does nothing" % name, bool(now) and bounds(now) == first)
    for tab in ("screenshots", "video", "about", "general"):
        press(c, win, tab)
        c.ok("%s: tab chosen, same size and place" % tab,
             c.until(lambda: tab_selected(c, win, tab), 6) and bounds(c.settings_window()) == first)
        c.move(20, 620)
        c.shot(tab)
    c.eyes("the title names the chosen tab; tabs General, Screenshots, Video, About")


@case("PREF-06", timeout=480)
def pref06(c):
    home = common.open_start(c)
    desktop_dark = c.vm.sh("defaults read -g AppleInterfaceStyle 2>/dev/null; true") == "Dark"
    win = open_settings(c)
    for mode, dark in (("Light", False), ("Dark", True), ("System", desktop_dark)):
        set_appearance(c, win, mode)
        check_level(c, "%s: Settings" % mode, settings_margin(win), dark)
        check_level(c, "%s: start window" % mode, margin(home), dark)
        c.shot("%s, start window" % mode)
    close_settings(c)
    c.capture()
    editor = c.app_window()
    win = open_settings(c)
    for mode, dark in (("Light", False), ("Dark", True)):
        set_appearance(c, win, mode)
        check_level(c, "%s: Settings" % mode, settings_margin(win), dark)
        check_level(c, "%s: editor" % mode, margin(editor), dark)
        c.shot("%s, editor" % mode)
    close_settings(c)
    c.key("cmd+w")
    c.no_window()
    video = record(c, 3)
    win = open_settings(c)
    set_appearance(c, win, "Light")
    right = min(video["x"] + 250, win["x"] - 4)
    if right - (video["x"] + 160) < 20:
        raise Stop("Settings covers the top bar of the video window")
    check_level(c, "Light: top bar of the video window", (video["x"] + 160, video["y"] + 4, right, video["y"] + 50),
                True)
    c.shot("Light, video window")
    close_settings(c)
    c.open_overlay()
    c.shot("Light, capture overlay")
    c.key("escape")
    c.eyes("the capture overlay's card and hint stay dark; System follows when the desktop look is changed "
           "(the desktop was not switched)")


@case("PREF-07", timeout=300)
def pref07(c):
    c.open({"name_template": "%T_%Y%m%d_%R_%%"})
    c.capture()
    c.key("cmd+s")
    c.no_window(15)
    picture = c.wait_file(SAVE, None).rsplit("/", 1)[-1]
    c.ok("screenshot name", re.fullmatch(r"Screenshot_\d{8}_[0-9a-zA-Z]{5}_%\.png", picture) is not None, picture)
    record(c, 4)
    video = save_video(c).rsplit("/", 1)[-1]
    c.ok("video name", re.fullmatch(r"Screencast_\d{8}_[0-9a-zA-Z]{5}_%\.mp4", video) is not None, video)


DEFAULTS = {"format": "Png", "fps": 15, "delay_secs": 5, "sound": False, "extra_dirs": [], "autosave": False,
            "appearance": "System", "quality": "High", "video_format": "Mp4", "copy_image": True,
            "copy_path": False, "jpeg_quality": 90, "autosave_movies": False, "shrink_retina": False,
            "after_capture": "OpenEditor", "clip_format": "Png", "external_editor": "Preview",
            "show_start_window": True, "apply_template_reopened": False,
            "name_template": "Snap %Y-%m-%d %H-%M-%S", "keys": {}}


def login_off(c):
    """Cleanup of a case that turned "Launch at login" on."""
    if not c.running():
        common.relaunch(c)
    if not c.settings_window():
        c.restart()  # Settings must be in front: no other window
    win = open_settings(c)
    if switch_on(c, win, "login"):
        press(c, win, "login", 2)
    if switch_on(c, win, "login"):
        c.env.log("  cleanup: Launch at login is still on")


@case("PREF-10", timeout=420)
def pref10(c):
    folder = common.guest_path(c, FILES + "/kept-extra")
    c.vm.sh('mkdir -p "$G/files/kept-extra"')
    c.open({"format": "Jpg", "fps": 30, "delay_secs": 9, "sound": True, "autosave": True, "quality": "Low",
            "copy_path": True, "appearance": "Light", "extra_dirs": [{"id": 1, "path": folder}],
            "next_folder_id": 2, "keys": {"area": AREA_KEY}})
    c.vm.sh('cp "$G/files/test.png" "%s/keep.png"' % SAVE)
    win = open_settings(c)
    if not switch_on(c, win, "login"):
        press(c, win, "login", 2)
        c.cleanup(lambda: login_off(c))
    c.eq("Launch at login before Reset", switch_on(c, win, "login"), True)
    c.shot("General before Reset")
    press(c, win, "reset", 2)
    data = c.settings()
    wrong = {k: data.get(k) for k, v in DEFAULTS.items() if data.get(k) != v}
    c.ok("settings back to defaults, extra folders gone", not wrong, "" if not wrong else str(wrong))
    c.eq("saved files stay", c.files(), ["keep.png"])
    c.eq("Launch at login after Reset", switch_on(c, win, "login"), True)
    c.eq("no question asked: DyoSnap windows", len(c.app_windows()), 1)
    c.shot("General after Reset")
    for tab in ("screenshots", "video"):
        press(c, win, tab)
        c.shot("%s after Reset" % tab)
    close_settings(c)

    c.open_overlay("cmd+4")
    c.ok("Command-4 opens the area overlay", True)
    c.key("escape")
    c.wait("overlay gone", lambda: not c.overlay(), 10)
    c.set_marker()
    c.full_shot()
    c.ok("Option-Command-6 takes the full screen", c.clip_kind() == "image 3840x2400", c.clip_kind())
    c.key("cmd+w")
    c.no_window()
    c.set_marker()
    c.key("cmd+2")
    c.wait("timed picture after Command-2", c.clip_is_image, 25)
    c.ok("Command-2 takes a timed capture", True)
    c.wait_window()
    c.key("cmd+w")
    c.no_window()
    c.open_record_overlay()
    c.ok("Command-3 opens the record overlay", record_button(c) is not None)
    c.key("escape")
    c.wait("overlay gone", lambda: not c.overlay(), 10)
    time.sleep(1)
    c.key("alt+cmd+0")
    c.wait_window("latest image")
    c.ok("Option-Command-0 opens the latest image", True)
    c.eyes("all three tabs show the default values")


@case("PREF-11", timeout=300)
def pref11(c):
    c.reset()
    common.forget_settings(c)
    c.launch()
    c.wait("start window of a first start", lambda: common.start_window(c), 25)
    time.sleep(1.5)
    win = open_settings(c, "screenshots")
    check_switches(c, win, (("autosave", False), ("shrink", False), ("copy_image", True), ("copy_path", False)))
    c.shot("Screenshots")
    scroll_settings(c, win, -2000)
    c.shot("Screenshots, scrolled")
    c.eyes("Open DyoSnap editor, 5 s, PNG, 90%, ~/Pictures/DyoSnap, 'Optional, up to 9', Copy the image with "
           "PNG, Preview")


@case("PREF-15", timeout=300)
def pref15(c):
    c.open({"format": "Jpg"})
    ed = c.editor()
    ed.park()
    c.shot("editor")
    c.key("cmd+s")
    c.no_window(15)
    path = c.wait_file(SAVE, SNAP_JPG)
    kind = c.file_type(path)
    c.ok("the file is .jpg and a JPEG", kind.startswith("JPEG") and len(c.files()) == 1, kind.split(",")[0])
    c.eyes("the editor chip says JPG")


@case("PREF-17", timeout=420)
def pref17(c):
    shots = common.guest_path(c, FILES + "/shots")
    c.vm.sh('rm -rf "${G:?}/files/shots"; mkdir -p "$G/files/shots"')
    common.open_start(c)
    win = open_settings(c, "screenshots")
    press(c, win, "save_folder", 2)
    common.wait_panel(c, "folder dialog")
    c.ok("a folder dialog opens", True)
    c.shot("folder dialog")
    common.panel_open(c, FILES + "/shots")
    c.wait("folder in the settings", lambda: c.settings().get("save_dir") == shots, 10)
    c.ok("settings name the chosen folder", True)
    c.shot("row with the new folder")
    c.move(win["x"] + 300, common.prefs(win, "save_folder")[1])
    time.sleep(2)
    c.shot("hover over the path")
    close_settings(c)
    c.capture()
    c.key("cmd+s")
    c.no_window(15)
    c.wait_file(FILES + "/shots", SNAP_NAME + r"\.png")
    c.eq("files in the chosen folder", len(c.files(FILES + "/shots")), 1)
    c.eq("files in the default folder", c.files(), [])
    home = common.show_start(c)
    spot = ui.at(home, *ui.THUMBS[0])
    c.wait("the file under Recent", lambda: images.near(c.screen().pixel(*spot), SAND, 20), 20)
    c.ok("Recent shows it", True)
    c.shot("Recent")
    c.eyes("the row shows the path with ~; hovering shows the full path")


@case("PREF-18", timeout=300)
def pref18(c):
    c.open({"autosave": True})
    ed = c.editor()
    c.wait_file(SAVE, SNAP_NAME + r"\.png")
    c.eq("files while the editor is open", len(c.files()), 1)
    ed.click("more")
    time.sleep(1.5)
    c.shot("'…' menu")
    ed.click("more")  # closes it
    time.sleep(1)
    ed.menu("show_in_files", saved=True)
    c.cleanup(lambda: c.vm.sh("killall Finder; true"))
    finder = lambda: any(w["owner"] == "Finder" and w["layer"] == 0 and w["w"] > 300 for w in c.vm.windows())
    c.wait("Finder window", finder, 20)
    c.ok("the row of 'Show in Finder' opens a Finder window", True)
    c.shot("Finder")
    c.vm.sh("killall Finder; true")
    c.wait("Finder window gone", lambda: not finder(), 15)
    c.click(ed.win["x"] + 250, ed.win["y"] + 29)  # an empty spot of the top bar: the editor gets the keys
    time.sleep(1)
    c.key("cmd+w")
    c.no_window()
    c.eq("files after closing", len(c.files()), 1)
    c.eyes("the '…' menu has the row 'Show in Finder'")


@case("PREF-26", timeout=360)
def pref26(c):
    work = common.guest_path(c, FILES + "/work")
    c.vm.sh('mkdir -p "$G/files/work"')
    c.open()
    win = open_settings(c, "screenshots")
    press(c, win, "add_folder", 2)
    common.wait_panel(c, "folder dialog")
    common.panel_open(c, FILES + "/work")
    c.wait("folder in the settings", lambda: c.settings().get("extra_dirs"), 10)
    c.eq("extra folders", [d["path"].replace(c.env.home, "~") for d in c.settings()["extra_dirs"]],
         [work.replace(c.env.home, "~")])
    c.ok("no shortcut set for it", not c.settings().get("keys", {}).get("folder1"))
    c.move(20, 620)
    c.shot("folder row")
    scroll_settings(c, win, -2000)
    c.shot("shortcuts")
    c.eyes("a row with folder icon, path and cross above 'More folders'; a row 'To work' under Shortcuts, "
           "'Not set'")


@case("PREF-34", timeout=360)
def pref34(c):
    common.open_start(c)
    win = open_settings(c, "screenshots")
    scroll_settings(c, win, -2000)
    x, y = common.prefs(win, "key_area")
    cap = (x - 80, y - 13, x + 26, y + 13)

    def recording():
        return images.find(c.screen(), lambda r, g, b: blue((r, g, b)), cap)[0] > 200

    press(c, win, "key_area", 1.5)
    c.ok("the keycap turns blue", recording())
    c.shot("Press keys")
    # Slowly: a key that arrives in the same frame as its modifier can get lost.
    c.input("keydown", "ctrl", "wait", 0.6, "keydown", "alt", "wait", 1, "key", "k", "wait", 0.6,
            "keyup", "alt", "keyup", "ctrl")
    c.wait("new keys in the settings", lambda: c.settings().get("keys", {}).get("area"), 10)
    got = c.settings()["keys"]["area"]
    c.eq("keys", {k: got.get(k) for k in AREA_KEY}, AREA_KEY)
    c.move(20, 620)
    time.sleep(1)
    c.ok("the keycap is not blue any more", not recording())
    c.shot("new keys")
    close_settings(c)
    c.shot("start window")
    painted = c.log_count("frozen picture painted")
    c.key("cmd+4")
    time.sleep(5)
    c.ok("Command-4 starts no capture", not c.overlay() and c.log_count("frozen picture painted") == painted)
    c.open_overlay("ctrl+alt+k")
    c.ok("Control-Option-K opens the area overlay", True)
    c.key("escape")
    c.eyes("the keycap read 'Press keys…', then ⌃⌥K; the Capture Area tile shows ⌃⌥K")


@case("PREF-40", timeout=300)
def pref40(c):
    c.reset()
    common.forget_settings(c)
    c.launch()
    c.wait("start window of a first start", lambda: common.start_window(c), 25)
    time.sleep(1.5)
    win = open_settings(c, "video")
    check_switches(c, win, (("autosave_movies", False),))
    c.move(20, 620)
    c.shot("Video")
    c.eyes("15 fps, High, MPEG-4 (.mp4), no GIF rows, ~/Movies, Record video ⌘3, Pause or resume and Stop "
           "recording 'Not set'")


@case("PREF-41", timeout=360)
def pref41(c):
    c.open()
    win = open_settings(c, "video")
    press(c, win, "fps", 1.5)
    c.shot("choices")
    press(c, win, "fps_30", 1.5)
    c.eq("fps in the settings", c.settings().get("fps"), 30)
    close_settings(c)
    c.open_record_overlay()
    time.sleep(2)
    c.shot("record panel")
    c.click(*ui.RECORD["record"])
    c.wait_recording()
    c.pause(5)
    c.stop_recording()
    info = c.video(save_video(c))
    c.eq("fps of the video", info["fps"], 30.0)
    c.eyes("choices 10, 15, 24, 30, 60; the record panel summary says 30 fps")


@case("PREF-46", timeout=360)
def pref46(c):
    other = common.guest_path(c, FILES + "/videos2")
    c.vm.sh('rm -rf "${G:?}/files/videos2"; mkdir -p "$G/files/videos2"')
    c.open()
    win = open_settings(c, "video")
    press(c, win, "video_folder", 2)
    common.wait_panel(c, "folder dialog")
    common.panel_open(c, FILES + "/videos2")
    c.wait("folder in the settings", lambda: c.settings().get("video_dir") == other, 10)
    c.ok("settings name the chosen folder", True)
    close_settings(c)
    record(c, 3)
    path = save_video(c, FILES + "/videos2")
    c.ok("written to the new folder", c.video(path)["codec"] == "h264", path.rsplit("/", 1)[-1])
    c.eq("videos in the default folder", c.files(MOVIES).count(path.rsplit("/", 1)[-1]), 0)


@case("PREF-47", timeout=300)
def pref47(c):
    c.open({"autosave_movies": True})
    c.start_recording()
    c.pause(5)
    c.bar_click("stop")
    c.wait("video window", lambda: not c.bar() and c.app_window(), 40)
    names = [n for n in c.files(MOVIES) if n.endswith(".mp4")]
    c.ok("file in the video folder when the window opens", len(names) == 1, ", ".join(names))
    time.sleep(4)
    c.ok("the window stays open", c.app_window() is not None and c.is_video_window(c.app_window()))
    c.shot("video window")


@case("PREF-51", timeout=360)
def pref51(c):
    c.open()
    win = open_settings(c)
    press(c, win, "sound")
    press(c, win, "screenshots")
    press(c, win, "autosave")
    press(c, win, "video")
    press(c, win, "fps", 1.5)
    press(c, win, "fps_30", 1.5)
    want = {"sound": True, "autosave": True, "fps": 30}
    close_settings(c)
    common.quit_app(c)
    common.relaunch(c)
    data = c.settings()
    c.eq("kept in settings.json", {k: data.get(k) for k in want}, want)
    win = open_settings(c)
    check_switches(c, win, (("sound", True),))
    c.shot("General")
    press(c, win, "screenshots")
    check_switches(c, win, (("autosave", True),))
    c.shot("Screenshots")
    press(c, win, "video")
    c.move(20, 620)
    c.shot("Video")
    c.eyes("the frame rate reads 30 fps")


def move_window(c, find, grab, to_x):
    """Drag a window by its header (at `grab` inside it) so that its left edge is at `to_x`."""
    for _ in range(2):
        win = find()
        x, y = win["x"] + grab[0], win["y"] + grab[1]
        c.drag(x, y, x + to_x - win["x"], y)
        time.sleep(1.5)
        if abs(find()["x"] - to_x) < 40:
            return find()
    raise Stop("could not move the window to x %d" % to_x)


@case("PREF-61", timeout=600)
def pref61(c):
    c.reset()
    common.forget_settings(c)
    c.launch()
    common.wait_start(c)

    def shown():
        # A first start has no settings.json until something is changed.
        if not c.vm.sh('[ -f "%s/settings.json" ] && echo yes; true' % CONFIG):
            return True
        return c.settings().get("show_start_window", True)

    open_settings(c)
    win = move_window(c, c.settings_window, (420, 22), 1300)
    home = move_window(c, lambda: common.start_window(c), (500, 22), 20)

    def same(label, want):
        time.sleep(1)
        c.eq("%s: settings.json" % label, shown(), want)
        c.eq("%s: switch" % label, switch_on(c, win, "start_window"), want)
        if common.start_window(c):
            c.eq("%s: box" % label, common.box_on(c, home), want)
        c.shot(label)

    same("fresh", True)
    press(c, win, "start_window")
    same("switch off", False)
    c.click(*ui.at(home, *ui.HOME["start_box"]))
    same("box ticked", True)
    c.click(*ui.at(home, *ui.HOME["start_box"]))
    same("box unticked", False)

    c.click(home["x"] + 500, home["y"] + 22)
    c.key("cmd+w")
    c.wait("start window closed", lambda: not common.start_window(c), 10)
    time.sleep(1)
    win = open_settings(c)
    for want in (True, False):
        press(c, win, "start_window")
        same("start window closed, switch %s" % ("on" if want else "off"), want)
        c.ok("no start window opens", not common.start_window(c))

    close_settings(c)
    common.quit_app(c)
    common.relaunch(c)
    time.sleep(3)
    c.ok("box off: no window at start", not c.app_windows())
    win = open_settings(c)
    press(c, win, "start_window", 2)
    c.eq("turned on again: settings.json", shown(), True)
    c.eq("turned on again: switch", switch_on(c, win, "start_window"), True)
    c.eq("turning it on opens no window: DyoSnap windows", len(c.app_windows()), 1)
    close_settings(c)
    common.quit_app(c)
    common.relaunch(c)
    home = common.wait_start(c)
    c.eq("next start: start window with the box ticked", common.box_on(c, home), True)
    c.shot("next start")
