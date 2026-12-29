"""PREF: the Settings window. Preconditions are written to settings.json, the controls under
test are clicked."""
import json
import os
import re
import time

import images
import ui
from backend import run
from common import (choose_folder, confirm_shortcuts, home_click, home_window, open_home,
                    open_settings, park, quit_from_tray, record, settings_window, videos)
from framework import AREA, BLUE, H, SAND, SNAP_NAME, Stop, W, case

# Window decorations of the Settings window: the close button, from the top right corner.
CLOSE = {"gnome": (18, 16), "kde": (14, 14)}


def capture_and_save(c):
    c.capture()
    c.be.key("Control", "s")
    c.no_window()


def defaults(data):
    """Settings that differ from the defaults."""
    want = {"format": "Png", "fps": 15, "delay_secs": 5, "sound": False, "extra_dirs": [], "autosave": False,
            "appearance": "System", "quality": "High", "video_format": "Mp4", "copy_image": True,
            "copy_path": False, "jpeg_quality": 90, "autosave_movies": False}
    return {k: data.get(k) for k, v in want.items() if data.get(k, v) != v}


def tabs(c, s, names, label):
    for name in names:
        s.click(name)
        s.shot("%s %s" % (label, name))


@case("PREF-01")
def pref01(c):
    c.open()
    s = open_settings(c)
    t = ui.TITLE[c.be.name]
    c.eq("size", "%dx%d" % (s.win["w"], s.win["h"] - t), "480x600")
    titles = []
    for tab in ("screenshots", "video", "about", "general"):
        s.click(tab)
        c.until(lambda: s.title() == "DyoSnap | " + tab.capitalize(), 0.8)
        titles.append(s.title())
    c.eq("title follows the tab", titles,
         ["DyoSnap | " + n for n in ("Screenshots", "Video", "About", "General")])
    x, y = s.win["x"] + s.win["w"] + 2, s.win["y"] + s.win["h"] + 2
    c.be.drag(x, y, x + 150, y + 100)
    time.sleep(1.2)
    w = settings_window(c)
    c.eq("not resizable", (w["w"], w["h"]), (s.win["w"], s.win["h"]))
    s.shot("settings")
    c.eyes("four tabs; no minimize or maximize (on KDE they may be drawn disabled, and minimize works: known)")


@case("PREF-02")
def pref02(c):
    c.open()
    s = open_settings(c)
    c.be.key("Control", "w")
    c.wait("closed with Ctrl+W", lambda: not settings_window(c))
    s = open_settings(c)
    dx, dy = CLOSE[c.be.name]
    c.be.click(s.win["x"] + s.win["w"] - dx, s.win["y"] + dy)
    c.wait("closed with the button", lambda: not settings_window(c))
    c.ok("both ways close it", True)
    time.sleep(0.8)
    for _ in range(2):
        c.be.key("Control", ",")
        time.sleep(1.5)
    c.eq("settings windows", len([w for w in c.windows() if w["w"] == 480]), 1)


@case("PREF-03")
def pref03(c):
    c.open()
    s = open_settings(c)
    before = s.shot("General")
    s.scroll(5)
    after = s.shot("after scrolling")
    w = s.win
    box = (w["x"], w["y"] + ui.TITLE[c.be.name], w["x"] + w["w"], w["y"] + w["h"])
    c.ok("the tab fits without scrolling", images.differing(before.crop(box), after.crop(box)) == 0)
    c.eyes("Launch at login off, Show start window on, Sound off, Appearance System, template "
           "'Snap %Y-%m-%d %H-%M-%S', Apply to reopened off, Reset all settings, no Permissions card")


@case("PREF-04")
def pref04(c):
    c.open()
    path = c.env.autostart
    s = open_settings(c)
    s.click("login", 1.5)
    c.until(lambda: "--background" in open(path).read(), 1.5)
    c.ok("autostart file written", os.path.exists(path) and "--background" in open(path).read())
    c.be.key("Control", "w")
    c.wait("closed", lambda: not settings_window(c))
    s = open_settings(c)
    x, y = s.at("login")
    blue = images.pixel(c.screen(), x - 12, y)  # the track left of the knob
    c.ok("switch stays on", blue[2] > 180 and blue[0] < 120, images.hexa(blue))
    s.click("login", 1.5)
    c.until(lambda: not os.path.exists(path), 1.5)
    c.ok("file gone after off", not os.path.exists(path))


def windows_brightness(c, what):
    """Mean brightness of the front window's content."""
    w = settings_window(c)
    return images.brightness(c.screen(), (w["x"] + 10, w["y"] + 100, w["x"] + w["w"] - 10, w["y"] + w["h"] - 10))


@case("PREF-06", timeout=240)
def pref06(c):
    c.keep_desktop()
    c.open()
    c.be.set_dark(False)
    c.capture()
    c.home()
    s = open_settings(c)
    for mode, dark in (("Light", False), ("Dark", True), ("System", False)):
        s.click("appearance")
        s.click("appearance_" + mode.lower(), 1.5)
        c.until(lambda: c.settings().get("appearance", "System") == mode
                and (windows_brightness(c, mode) < 90 if dark else windows_brightness(c, mode) > 180), 1.5)
        c.eq("setting", c.settings().get("appearance", "System"), mode)
        level = windows_brightness(c, mode)
        c.ok("Settings %s" % ("dark" if dark else "light"), level < 90 if dark else level > 180, "%.0f" % level)
        s.shot(mode)
    c.be.set_dark(True)
    c.until(lambda: windows_brightness(c, "system") < 90, 1)
    level = windows_brightness(c, "system")
    c.ok("System follows the desktop", level < 90, "%.0f" % level)
    s.shot("System with a dark desktop")
    c.eyes("home window and editor change at once with the Settings; video window and overlay stay dark")


def saved_names(c):
    return c.files()


@case("PREF-07", timeout=200)
def pref07(c):
    c.open({"name_template": "%T_%Y%m%d_%R_%%"})
    capture_and_save(c)
    record(c, 3)
    c.be.key("Control", "s")
    c.no_window(30)
    c.wait("video", lambda: videos(c))
    names = c.files() + videos(c)
    pattern = r"Screenshot_\d{8}_[0-9a-zA-Z]{5}_%\.png\nScreencast_\d{8}_[0-9a-zA-Z]{5}_%\.mp4"
    c.ok("names", re.fullmatch(pattern, "\n".join(names)) is not None, ", ".join(names))


@case("PREF-08")
def pref08(c):
    c.open({"name_template": "%y %H%M%S a/b:c %q"})
    capture_and_save(c)
    names = c.files()
    c.ok("year, time, dashes, %q as text", len(names) == 1
         and re.fullmatch(r"\d\d \d{6} a-b-c %q\.png", names[0]) is not None, ", ".join(names))
    c.open({"name_template": ""})
    capture_and_save(c)
    names = c.files()
    c.ok("empty template", len(names) == 1 and re.fullmatch(SNAP_NAME + r"\.png", names[0]) is not None,
         ", ".join(names))


@case("PREF-09")
def pref09(c):
    source = os.path.join(c.env.files, "test.png")
    for on in (False, True):
        c.open({"apply_template_reopened": on})
        c.second(source)
        c.window_editor(SAND)
        c.be.key("Control", "s")
        c.no_window()
        names = c.files()
        if on:
            c.ok("on: the template names it", len(names) == 1
                 and re.fullmatch(SNAP_NAME + r"\.png", names[0]) is not None, ", ".join(names))
        else:
            c.eq("off: the name is test", names, ["test.png"])


@case("PREF-10", timeout=200)
def pref10(c):
    changed = {"format": "Jpg", "fps": 30, "delay_secs": 9, "sound": True, "autosave": True,
               "quality": "Low", "copy_path": True}
    c.open(changed)
    with open(os.path.join(c.env.save, "keep.png"), "wb") as f:
        f.write(open(os.path.join(c.env.files, "test.png"), "rb").read())
    s = open_settings(c)
    s.click("login", 1.5)
    c.until(lambda: os.path.exists(c.env.autostart), 1.5)
    c.be.click(*s.at("reset"))
    time.sleep(2)  # the whole time: saved files and the autostart file must stay
    c.eq("values back to defaults", defaults(c.settings()), {})
    c.eq("saved files stay", c.files(), ["keep.png"])
    c.ok("Launch at login keeps its state", os.path.exists(c.env.autostart))
    c.eq("no question", len([w for w in c.windows() if w["w"] == 480]), 1)
    s.shot("General after Reset")
    tabs(c, s, ("screenshots", "video"), "after Reset,")
    c.eyes("all tabs show the defaults")


@case("PREF-11")
def pref11(c):
    c.open()
    s = open_settings(c, "screenshots")
    s.shot("Screenshots")
    s.scroll()
    s.shot("Screenshots, scrolled")
    c.eyes("Open DyoSnap editor, 5 s, PNG, 90%, ~/DyoSnap (the VM's save folder), 'Optional, up to 9', "
           "Autosave off, Shrink off, Copy the image on, Copy the path off, Default App")


@case("PREF-14")
def pref14(c):
    c.open()
    s = open_settings(c, "screenshots")
    y = s.at("after")[1] + 39
    for x, want in ((150, 1), (470, 30)):
        c.be.drag(s.win["x"] + 290, y, s.win["x"] + x, y)
        c.until(lambda: c.settings().get("delay_secs") == want, 1.2)
        c.eq("slider stops at %d" % want, c.settings().get("delay_secs"), want)
    s.shot("slider at 30")
    s.scroll()
    s.shot("shortcut list")
    s.scroll(-30)
    c.settle()
    c.be.drag(s.win["x"] + 385, y, s.win["x"] + 150, y)
    c.until(lambda: c.settings().get("delay_secs") == 1, 1.2)
    c.eq("back to 1", c.settings().get("delay_secs"), 1)
    c.be.key("Control", "w")
    c.until(lambda: not settings_window(c), 1)
    open_home(c)
    c.shot("home button")
    c.close_windows()
    c.set_marker()
    start = time.time()
    c.be.key("Super", "Shift", "t")
    c.wait("timed picture", c.clip_is_image, 15)
    took = time.time() - start
    c.ok("waits 1 s", 0.8 <= took <= 4, "%.1f s" % took)
    c.eyes("row 'Timed capture (30 s)' and home button '(1 s)'")


@case("PREF-15")
def pref15(c):
    c.open({"format": "Jpg"})
    ed = c.editor()
    ed.park()
    c.shot("editor")
    c.be.key("Control", "s")
    c.no_window()
    names = c.files()
    head = open(os.path.join(c.env.save, names[0]), "rb").read(3) if names else b""
    c.ok("a JPEG .jpg", len(names) == 1 and names[0].endswith(".jpg") and head == b"\xff\xd8\xff", ", ".join(names))
    c.eyes("the chip says JPG")


@case("PREF-17", timeout=200)
def pref17(c):
    shots = os.path.join(c.env.files, "shots")
    c.clear_folder(shots)
    c.open()
    s = open_settings(c, "screenshots")
    s.click("folder", 2)
    c.until(c.dialog_window, 2)
    c.ok("a folder dialog opens", c.dialog_window() is not None)
    choose_folder(c, shots)
    c.eq("save_dir", c.settings().get("save_dir"), shots)
    s.shot("row with the new folder")
    c.be.move(s.win["x"] + 300, s.at("folder")[1])
    time.sleep(1.5)
    c.shot("hover")
    c.close_windows()
    capture_and_save(c)
    c.ok("file lands there", len(c.files(shots)) == 1, ", ".join(c.files(shots)))
    open_home(c)
    time.sleep(1.5)
    c.shot("Recent")
    c.eyes("path shown with ~, full path on hover, Recent shows the file")


@case("PREF-18")
def pref18(c):
    c.open({"autosave": True})
    c.capture()
    c.wait("autosaved file", lambda: c.files(), 8)
    c.ok("file right after the capture", True)
    c.be.key("Control", "w")
    c.no_window()
    c.eq("files", len(c.files()), 1)
    c.be.key("Super", "Shift", "e")
    ed = c.window_editor(BLUE)
    c.act(lambda: ed.click("more"), 1, ed.win)
    c.shot("menu")
    c.eyes("the '…' menu offers Show in Files")


@case("PREF-19")
def pref19(c):
    c.open({"autosave": True})
    ed = c.editor()
    c.wait("autosaved file", lambda: c.files(), 8)
    c.be.key("l")
    ed.draw((60, 60), (300, 60))
    c.be.key("Control", "s")
    c.no_window()
    names = c.files()
    c.ok("one file, with the drawing", len(names) == 1
         and images.red(images.load(os.path.join(c.env.save, names[0]))) > 500, ", ".join(names))


@case("PREF-22")
def pref22(c):
    c.open({"copy_image": False, "copy_path": False})
    c.set_marker()
    ed = c.editor()
    time.sleep(1)
    ed.park()
    c.shot("editor")
    c.eq("old clipboard unchanged", c.clip_kind(), "marker")
    c.eyes("the status says 'Not on the clipboard'")


@case("PREF-23")
def pref23(c):
    c.open({"autosave": True, "copy_path": True, "copy_image": False})
    c.set_marker()
    ed = c.editor()
    c.wait("path on the clipboard", lambda: c.be.clip_text() not in ("", c.marker), 8)
    ed.park()
    c.shot("editor")
    names = c.files()
    c.eq("pasted text", c.be.clip_text(), os.path.join(c.env.save, names[0]) if names else "")
    c.eyes("the status says 'Path on the clipboard'")


@case("PREF-24")
def pref24(c):
    c.open()
    s = open_settings(c, "screenshots")
    s.click("external")
    c.shot("list")
    c.be.key("Escape")
    c.eyes("the list has Default App and Choose…")


@case("PREF-26", timeout=200)
def pref26(c):
    work = os.path.join(c.env.files, "work")
    c.keep_desktop()
    c.open()
    s = open_settings(c, "screenshots")
    s.click("add_folder", 2)
    choose_folder(c, work)
    confirm_shortcuts(c)
    c.wait("folder in the settings", lambda: c.settings().get("extra_dirs"), 8)
    c.eq("folder", [d["path"] for d in c.settings()["extra_dirs"]], [work])
    s = open_settings(c)
    s.click("screenshots")
    s.shot("row")
    s.scroll()
    s.shot("shortcuts")
    c.eyes("a row with folder icon, path and cross; 'To work' under Shortcuts, 'Not set'")


def with_folders(c, count):
    """Settings with `count` extra folders; the desktop asks about their shortcuts once."""
    dirs = []
    for i in range(count):
        path = os.path.join(c.env.files, "extra%d" % (i + 1))
        os.makedirs(path, exist_ok=True)
        dirs.append({"id": i + 1, "path": path})
    c.keep_desktop()
    c.open({"extra_dirs": dirs, "next_folder_id": count + 1})
    confirm_shortcuts(c)
    return dirs


@case("PREF-27", timeout=200)
def pref27(c):
    dirs = with_folders(c, 1)
    s = open_settings(c, "screenshots")
    for path in (c.env.save, dirs[0]["path"]):
        s.click("screenshots")
        c.be.click(s.win["x"] + 401, s.at("add_folder")[1] + 40)
        c.dialog()
        choose_folder(c, path)
        time.sleep(1.5)
        c.eq("folders after adding %s" % os.path.basename(path), [d["path"] for d in c.settings()["extra_dirs"]],
             [dirs[0]["path"]])
        s = open_settings(c)


@case("PREF-28", timeout=200)
def pref28(c):
    with_folders(c, 9)
    s = open_settings(c, "screenshots")
    s.scroll(6)
    img = s.shot("nine folders")
    # Find the button by trying the column: a disabled button opens no dialog anywhere in it.
    for dy in (-60, -20, 20, 60):
        c.be.click(s.win["x"] + 401, s.win["y"] + 420 + dy)
        time.sleep(0.5)
    time.sleep(1.5)
    c.ok("no folder dialog", c.dialog_window() is None)
    c.eq("folders", len(c.settings()["extra_dirs"]), 9)
    c.eyes("'Add folder' is greyed after the ninth folder")


@case("PREF-32", timeout=200)
def pref32(c):
    ro = os.path.join(c.env.files, "extra1")
    with_folders(c, 1)
    os.chmod(ro, 0o500)
    c.cleanup(lambda: os.chmod(ro, 0o755))
    c.be.set_shortcut("folder1", "<Super><Shift>b")
    time.sleep(2)
    c.close_windows() if c.windows() else None
    c.set_marker()
    c.be.key("Super", "Shift", "b")
    c.wait("overlay", c.overlay)
    c.settle()
    c.be.drag(*AREA)
    c.wait("picture on the clipboard", c.clip_is_image)
    time.sleep(1.5)
    c.shot("after the capture")
    c.eq("files", c.files(ro) + c.files(), [])
    c.eq("clipboard", c.clip_kind(), "image 501x241")


@case("PREF-33")
def pref33(c):
    c.open()
    s = open_settings(c, "screenshots")
    s.scroll()
    before = s.shot("shortcuts")
    c.be.click(s.win["x"] + 400, s.win["y"] + ui.TITLE[c.be.name] + 284)
    time.sleep(1)
    park(c)
    after = c.settle()
    c.ok("rows are not clickable", images.differing(before, after, (s.win["x"], s.win["y"] + 40,
         s.win["x"] + 480, s.win["y"] + 600)) == 0)
    c.eyes("Super+Shift+C, G, F, T, W, E; clipboard Not set; the hint about the desktop's settings")


@case("PREF-40")
def pref40(c):
    c.open()
    s = open_settings(c, "video")
    s.shot("Video")
    c.eyes("15 fps, High, MPEG-4 (.mp4), no GIF rows, ~/Movies (the VM's folder), Autosave off, "
           "Record video Super+Shift+V, the other two Not set")


@case("PREF-41", timeout=200)
def pref41(c):
    c.open()
    s = open_settings(c, "video")
    s.click("fps")
    c.shot("choices")
    c.be.click(s.win["x"] + 380, s.win["y"] + ui.TITLE[c.be.name] + 232)
    c.until(lambda: c.settings().get("fps") == 30, 1)
    c.eq("fps", c.settings().get("fps"), 30)
    c.close_windows()
    c.record_overlay()
    c.shot("record panel")
    c.be.click(*ui.RECORD["record"])
    c.wait_recording()
    time.sleep(5)
    c.stop_recording()
    c.be.key("Control", "s")
    c.no_window(30)
    c.wait("video", lambda: videos(c))
    info = c.video(os.path.join(c.env.movies, videos(c)[0]))
    c.eq("ffprobe fps", info["fps"], 30.0)
    c.eyes("choices 10, 15, 24, 30, 60; the record panel summary says 30 fps")


@case("PREF-43")
def pref43(c):
    c.open()
    s = open_settings(c, "video")
    s.click("save_as")
    c.be.click(s.win["x"] + 340, s.win["y"] + ui.TITLE[c.be.name] + 283)
    c.until(lambda: c.settings().get("video_format") == "Gif", 1.2)
    c.eq("format", c.settings().get("video_format"), "Gif")
    s.shot("GIF rows")
    c.eyes("three rows: GIF frame rate 10 fps, GIF quality High, GIF size 100%")


@case("PREF-46", timeout=200)
def pref46(c):
    other = os.path.join(c.env.files, "videos2")
    c.clear_folder(other)
    c.open()
    s = open_settings(c, "video")
    s.click("video_folder", 2)
    choose_folder(c, other)
    c.eq("video_dir", c.settings().get("video_dir"), other)
    c.close_windows()
    record(c, 3)
    c.be.key("Control", "s")
    c.no_window(30)
    c.wait("file", lambda: c.files(other), 15)
    c.ok("written to the new folder", c.files(other)[0].endswith(".mp4"), c.files(other)[0])


@case("PREF-47")
def pref47(c):
    c.open({"autosave_movies": True})
    record(c, 5)
    c.ok("file there when the window opens", len(videos(c)) == 1, ", ".join(videos(c)))
    time.sleep(2)
    c.ok("window stays open", len(c.windows()) == 1)


@case("PREF-51", timeout=220)
def pref51(c):
    c.open()
    s = open_settings(c)
    s.click("sound")
    s.click("screenshots")
    s.click("autosave")
    s.click("video")
    s.click("fps")
    c.be.click(s.win["x"] + 380, s.win["y"] + ui.TITLE[c.be.name] + 232)
    want = {"sound": True, "autosave": True, "fps": 30}
    c.until(lambda: all(c.settings().get(k) == v for k, v in want.items()), 1.5)
    quit_from_tray(c)
    c.may_quit = False
    c.launch()
    data = c.settings()
    c.eq("kept in settings.json", {k: data.get(k) for k in want}, want)
    s = open_settings(c)
    s.shot("General")
    tabs(c, s, ("screenshots", "video"), "after restart,")
    c.eyes("Sound effects, Autosave screenshots on and 30 fps are shown")


def start_with(c, text):
    """Start the app as after a start by hand with this settings.json."""
    c.reset()
    with open(os.path.join(c.env.config, "settings.json"), "w") as f:
        f.write(text)
    c.scene()
    c.launch(background=False)
    time.sleep(2)


@case("PREF-52")
def pref52(c):
    broken = '{"sound": "yes"}'
    start_with(c, broken)
    c.wait("home window", lambda: home_window(c))
    c.ok("home window shows", True)
    s = open_settings(c)
    s.shot("General")
    with open(os.path.join(c.env.config, "settings.json")) as f:
        c.note("broken file %s by the start" % ("untouched" if f.read() == broken else "overwritten"))
    c.eyes("all values are defaults")


@case("PREF-53")
def pref53(c):
    start_with(c, '{"welcomed": true, "format": "Jp')
    c.ok("starts", c.running())
    c.close_windows()
    capture_and_save(c)
    names = c.files()
    c.ok("defaults", len(names) == 1 and re.fullmatch(SNAP_NAME + r"\.png", names[0]) is not None, ", ".join(names))


@case("PREF-54")
def pref54(c):
    start_with(c, json.dumps({"welcomed": True, "appearance": "Sepia", "format": "Jpg", "fps": 30}))
    s = open_settings(c)
    s.shot("General")
    c.close_windows()
    capture_and_save(c)
    names = c.files()
    c.ok("other values kept", len(names) == 1 and names[0].endswith(".jpg") and c.settings().get("fps") == 30,
         ", ".join(names))
    c.eyes("Appearance shows System")


@case("PREF-55")
def pref55(c):
    start_with(c, json.dumps({"welcomed": True, "gif_quality": 60, "video_format": "Gif"}))
    c.wait("home window", lambda: home_window(c))
    c.ok("home window shows at start", True)
    c.shot("home")
    s = open_settings(c, "video")
    s.shot("Video")
    c.eyes("the box is ticked; GIF size 60%, everything else default")


@case("PREF-56", timeout=220)
def pref56(c):
    dirs = [{"id": 1, "path": "relative/folder"}, {"id": 0, "path": os.path.join(c.env.files, "zero")}]
    for i in range(12):
        path = os.path.join(c.env.files, "many%d" % i)
        os.makedirs(path, exist_ok=True)
        dirs.append({"id": i + 2, "path": path})
    dirs.insert(3, {"id": dirs[2]["id"], "path": os.path.join(c.env.files, "double-id")})
    dirs.insert(5, {"id": 40, "path": dirs[2]["path"]})
    c.keep_desktop()
    c.open({"extra_dirs": dirs, "next_folder_id": 50})
    confirm_shortcuts(c)
    c.ok("no crash", c.running())
    s = open_settings(c, "screenshots")
    s.shot("list")
    s.scroll(6)
    s.shot("list, scrolled")
    s.scroll(-25)
    s.click("autosave", 1.5)  # any change writes the file
    c.until(lambda: len(c.settings().get("extra_dirs", [])) <= 9, 1.5)
    kept = c.settings().get("extra_dirs", [])
    paths, ids = [d["path"] for d in kept], [d["id"] for d in kept]
    c.ok("at most 9, unique, valid", 0 < len(kept) <= 9 and len(set(paths)) == len(paths)
         and len(set(ids)) == len(ids) and 0 not in ids and all(p.startswith("/") for p in paths),
         "%d entries" % len(kept))


@case("PREF-57")
def pref57(c):
    c.open({"hotkeys": False})
    c.be.key("Super", "Shift", "c")
    time.sleep(3)
    c.ok("shortcut does nothing", not c.windows())
    keys = [label for _, label, p in c.be.tray_menu()[2] if p.get("shortcut") and label != "Quit"]
    c.eq("tray entries with keys", keys, [])
    open_home(c)
    c.shot("home")
    c.eyes("home tiles show no keys")


def resize(c, win, dw, dh):
    x, y = win["x"] + win["w"] + 2, win["y"] + win["h"] + 2
    c.act(lambda: c.be.drag(x, y, x + dw, y + dh), 1.5)
    return home_window(c) or c.app_window()


@case("PREF-58", timeout=220)
def pref58(c):
    c.open()
    win = c.home()
    bigger = resize(c, win, 160, 90)
    size = (bigger["w"], bigger["h"])
    c.ok("resized", size[0] > win["w"] + 100, "%dx%d" % size)
    c.be.key("Control", "w")
    c.no_window()
    win = c.home()
    c.eq("after close", (win["w"], win["h"]), size)
    c.be.key("Control", "w")
    c.no_window()
    quit_from_tray(c)
    c.may_quit = False
    c.note("window_size %s" % c.settings().get("window_size"))
    c.launch()
    win = c.home()
    c.eq("after restart", (win["w"], win["h"]), size)
    c.act(lambda: c.be.click(win["x"] + win["w"] // 2, win["y"] + 14, times=2), 1.5)
    big = c.app_window() or c.windows()[0]
    c.ok("maximized by double click", c.be.maximize_state(big))
    c.be.key("Control", "w")
    c.no_window()
    win = c.home()
    c.eq("maximized size not saved", (win["w"], win["h"]), size)


def double_click_title(c, win):
    c.be.click(win["x"] + win["w"] // 2 - 100, win["y"] + 14, times=2)
    time.sleep(1.5)


@case("PREF-60", timeout=260)
def pref60(c):
    c.open()

    def try_settings(label):
        s = open_settings(c) if not settings_window(c) else None
        win = settings_window(c)
        size = (win["w"], win["h"])
        double_click_title(c, win)
        now = settings_window(c)
        c.ok("%s: not maximized" % label, (now["w"], now["h"]) == size and not c.be.maximize_state(now),
             "%dx%d" % (now["w"], now["h"]))
        from common import Settings
        s = Settings(c, now)
        s.click("about")
        c.until(lambda: s.title().endswith("About"), 0.8)
        c.ok("%s: tabs react" % label, s.title().endswith("About"), s.title())
        s.click("general")

    c.home()
    try_settings("with the home window")
    c.close_windows()
    c.be.tray_click("Settings…")
    c.wait("settings", lambda: settings_window(c))
    time.sleep(1.5)
    try_settings("from the tray")
    win = settings_window(c)
    size = (win["w"], win["h"])
    c.second(os.path.join(c.env.files, "test.png"))
    time.sleep(4)
    now = settings_window(c)  # before it gets the focus again
    c.ok("keeps its size when a picture opens", (now["w"], now["h"]) == size,
         "%dx%d -> %dx%d" % (*size, now["w"], now["h"]))
    c.be.tray_click("Settings…")
    time.sleep(1.5)
    c.shot("settings over the editor")
    try_settings("with a picture open")
    win = settings_window(c)
    c.be.drag(win["x"] + 100, win["y"] + 14, win["x"] + 400, win["y"] + 70)
    time.sleep(1)
    moved = settings_window(c)
    c.ok("can be moved", (moved["x"], moved["y"]) != (win["x"], win["y"]))
    c.be.click(moved["x"] + 100, moved["y"] + 14, button="right")
    time.sleep(1)
    c.shot("title bar menu")
    c.be.key("Escape")
    c.close_windows()
    win = c.home()
    double_click_title(c, win)
    c.ok("home maximizes", c.be.maximize_state(c.app_window() or c.windows()[0]))
    big = c.app_window() or c.windows()[0]
    double_click_title(c, big)
    again = c.app_window() or c.windows()[0]
    c.eq("and restores", (again["w"], again["h"]), (win["w"], win["h"]))
    c.eyes("GNOME: Maximize is greyed in the title bar menu")


@case("PREF-61", timeout=260)
def pref61(c):
    c.open()
    shown = lambda: c.settings().get("show_start_window", True)
    home = c.home()
    s = open_settings(c)
    s.click("start_window", 1.2)
    c.until(lambda: shown() is False, 1.2)
    c.eq("switch off", shown(), False)
    s.shot("switch off, box")
    c.be.key("Control", "w")
    c.wait("settings closed", lambda: not settings_window(c))
    home_click(c, "start_box", home)
    c.until(lambda: shown() is True, 1.2)
    c.eq("box ticks", shown(), True)
    s = open_settings(c)
    s.shot("box ticked, switch")
    c.be.key("Control", "w")
    c.wait("settings closed", lambda: not settings_window(c))
    home_click(c, "start_box", home)
    c.until(lambda: shown() is False, 1.2)
    c.eq("box unticks", shown(), False)
    c.be.key("Control", "w")
    c.no_window()
    c.be.tray_click("Settings…")
    c.wait("settings", lambda: settings_window(c))
    time.sleep(1.5)
    from common import Settings
    s = Settings(c, settings_window(c))
    for want in (True, False):
        s.click("start_window", 1.2)
        c.until(lambda: shown() is want, 1.2)
        c.eq("switch with home closed", shown(), want)
    c.close_windows()
    quit_from_tray(c)
    c.may_quit = False
    c.launch(background=False)
    time.sleep(3.2)  # watched from the start of the app
    c.ok("box off: no window at start", not c.windows())
    c.be.tray_click("Settings…")
    c.wait("settings", lambda: settings_window(c))
    time.sleep(1.5)
    Settings(c, settings_window(c)).click("start_window", 1.2)
    time.sleep(1.2)  # the whole time: nothing may open
    c.eq("turning it on opens nothing", len(c.windows()), 1)
    c.close_windows()
    quit_from_tray(c)
    c.may_quit = False
    c.launch(background=False)
    c.wait("home window at the next start", lambda: home_window(c))
    time.sleep(1)
    c.shot("home at the next start")
    c.eyes("switch and box show the same state in the pictures")


def pick(c, s, name, dy, x=None):
    """Open a list in Settings and click the entry `dy` below its button."""
    s.click(name)
    bx, by = s.at(name)
    c.act(lambda: c.be.click(x + s.win["x"] if x else bx - 10, by + dy), 1, s.win)


@case("PREF-44")
def pref44(c):
    c.open({"video_format": "Gif", "fps": 60})
    s = open_settings(c, "video")
    y = s.win["y"] + ui.TITLE[c.be.name] + 227
    c.be.drag(s.win["x"] + 334, y, s.win["x"] + 440, y)
    c.until(lambda: c.settings().get("gif_fps") == 30, 1.2)
    c.eq("maximum", c.settings().get("gif_fps"), 30)
    s.shot("maximum at 60 fps")
    pick(c, s, "fps", 39)
    c.until(lambda: c.settings().get("fps") == 10, 1)
    c.eq("recording rate", c.settings().get("fps"), 10)
    s.shot("recording rate 10")
    pick(c, s, "fps", 123)
    c.until(lambda: c.settings().get("fps") == 30, 1)
    c.eq("recording rate again", c.settings().get("fps"), 30)
    c.eq("old value returns", c.settings().get("gif_fps"), 30)
    s.shot("recording rate 30")
    c.eyes("the GIF frame rate slider reads 30, then 10, then 30 fps")


@case("PREF-45")
def pref45(c):
    c.open({"video_format": "Gif"})
    s = open_settings(c, "video")
    y = s.win["y"] + ui.TITLE[c.be.name] + 306
    at = 385
    for x, want in ((150, 10), (460, 100), (150, 10)):
        c.be.drag(s.win["x"] + at, y, s.win["x"] + x, y)
        c.until(lambda: c.settings().get("gif_size") == want, 1.2)
        c.eq("size stops at %d" % want, c.settings().get("gif_size"), want)
        at = 233 if want == 10 else 385
    c.act(lambda: c.be.click(s.win["x"] + 400, s.win["y"] + ui.TITLE[c.be.name] + 267), 1, s.win)
    c.be.click(s.win["x"] + 390, s.win["y"] + ui.TITLE[c.be.name] + 267 + 67)
    c.until(lambda: c.settings().get("gif_palette") == "Medium", 1)
    c.eq("quality", c.settings().get("gif_palette"), "Medium")
    c.be.key("Control", "w")
    c.wait("closed", lambda: not settings_window(c))
    s = open_settings(c, "video")
    s.shot("after reopening")
    data = c.settings()
    c.eq("values stay", (data.get("gif_size"), data.get("gif_palette")), (10, "Medium"))
    c.eyes("size 10% and quality Medium are shown")
