"""TRAY: the tray icon and its menu. Entries are chosen over D-Bus."""
import os
import shutil
import time

import images
import ui
from backend import run
from common import (close_others, fake_opener, home_click, home_window, open_settings, others,
                    park, quit_from_tray, settings_window)
from framework import AREA, BLUE, GREEN, H, SAND, SNAP_NAME, Stop, W, case

MENU = ["Capture Area", "Capture Previous Area", "Capture Fullscreen", "Record Video", "-",
        "Open…", "Open from Clipboard", "Open Latest Image", "-", "Latest Snaps", "Saved Snaps Folder",
        "-", "Settings…", "Quit"]
REC_MENU = ["Finish Recording", "Pause / Resume", "Cancel Recording"]
NO_TRAY = "[]"  # enabled-extensions without AppIndicator


def entries(c):
    """Top level tray entries (the files below Latest Snaps are left out)."""
    out, inside = [], False
    for _, label, props in c.be.tray_menu()[2]:
        if label == "Latest Snaps":
            out.append(label)
            inside = True
            continue
        if inside and label not in ("-", "Saved Snaps Folder"):
            continue
        inside = False
        out.append(label)
    return out


def latest_snaps(c):
    labels = [e[1] for e in c.be.tray_menu()[2]]
    part = labels[labels.index("Latest Snaps") + 1:labels.index("Saved Snaps Folder")]
    return [n for n in part if n != "-"]


def key_of(props):
    return "+".join(props["shortcut"][0]) if props.get("shortcut") else ""


def item_prop(c, name):
    item = c.be.tray_item()
    return c.be.prop(item[0], item[1], "org.kde.StatusNotifierItem", name)


def pids():
    return run(["pgrep", "-x", "dyosnap"]).stdout.decode().split()


@case("TRAY-01")
def tray01(c):
    c.open()
    c.eq("entries", entries(c), MENU)
    keys = {label: key_of(props) for _, label, props in c.be.tray_menu()[2] if label != "-"}
    want = {"Capture Area": "Super+Shift+c", "Capture Previous Area": "Super+Shift+g",
            "Capture Fullscreen": "Super+Shift+f", "Record Video": "Super+Shift+v",
            "Open Latest Image": "Super+Shift+e", "Open…": "", "Open from Clipboard": "", "Settings…": ""}
    wrong = {k: keys.get(k) for k, v in want.items() if keys.get(k) != v}
    c.ok("menu data carries the desktop's keys", not wrong, str(wrong or "as bound"))
    if c.be.name == "kde":
        c.keep_desktop()
        for dark in (False, True):
            c.be.set_dark(dark)
            c.shot("panel, %s" % ("dark" if dark else "light"))
        c.eyes("the camera icon is readable on the light and on the dark panel, shaped as in the macOS menu bar "
               "(rounded body and bump, one large round lens hole)")
    else:
        c.shot("panel")
        c.eyes("the camera icon is readable in the panel, shaped as in the macOS menu bar (rounded body and "
               "bump, one large round lens hole); GNOME draws no keys")


@case("TRAY-02")
def tray02(c):
    c.open()
    for label, size in (("Capture Area", "image 501x241"), ("Capture Fullscreen", "image %dx%d" % (W, H)),
                        ("Capture Previous Area", "image 501x241")):
        c.set_marker()
        c.be.tray_click(label)
        if label == "Capture Area":
            c.wait("overlay", c.overlay)
            c.settle()
            c.be.drag(*AREA)
        c.wait_window()
        c.wait("picture on the clipboard", c.clip_is_image)
        c.eq(label, c.clip_kind(), size)
        c.shot(label)
        c.be.key("Control", "w")
        c.no_window()
    c.eyes("each picture opened in the editor in front")


@case("TRAY-03")
def tray03(c):
    c.open()
    c.be.tray_click("Record Video")
    c.wait("overlay", c.overlay)
    c.settle()
    c.shot("record overlay")
    c.be.key("Escape")
    c.no_window()
    c.ok("Esc closes it, nothing records", not c.recording())
    c.eyes("the overlay is the record area overlay (frame and Record panel)")


@case("TRAY-04")
def tray04(c):
    c.open()
    c.be.tray_click("Open…")
    c.dialog()
    c.ok("file dialog alone", not c.windows(), "%d DyoSnap windows" % len(c.windows()))
    c.shot("dialog")
    c.dialog_enter(os.path.join(c.env.files, "test.png"))
    ed = c.window_editor(SAND)
    box = ed.pic
    c.eq("editor shows the PNG", "%dx%d" % (box[2] - box[0], box[3] - box[1]), "800x600")


@case("TRAY-05")
def tray05(c):
    c.open()
    with open(os.path.join(c.env.files, "other.png"), "rb") as f:
        c.be.clip_set(f.read(), "image/png")
    time.sleep(0.8)
    c.be.tray_click("Open from Clipboard")
    ed = c.window_editor(GREEN, "editor with the clipboard picture")
    c.ok("picture opens", ed.pic is not None)
    c.be.key("Control", "w")
    c.no_window()
    c.set_marker()
    c.be.tray_click("Open from Clipboard")
    time.sleep(2.5)
    c.shot("with plain text")
    c.ok("no editor for text", not any(w["w"] == 772 for w in c.windows()))
    c.eyes("toast 'There is no picture on the clipboard'")


@case("TRAY-06")
def tray06(c):
    c.open()
    c.be.tray_click("Open Latest Image")
    time.sleep(2.5)
    c.shot("fresh profile")
    c.ok("no editor on a fresh profile", not any(w["w"] == 772 for w in c.windows()))
    for _ in c.windows():
        c.be.key("Control", "w")
        time.sleep(0.8)
    c.capture()
    c.be.key("Control", "w")
    c.no_window()
    c.set_marker()
    c.be.tray_click("Open Latest Image")
    ed = c.window_editor(BLUE, "Open Latest Image")
    c.ok("the unsaved screenshot opens", ed.pic is not None and c.files() == [])
    c.eyes("toast 'No screenshot taken yet' in the first picture")


@case("TRAY-07")
def tray07(c):
    c.open()
    c.eq("fresh entry", latest_snaps(c), ["Nothing saved yet"])
    greyed = [p.get("enabled", True) for _, label, p in c.be.tray_menu()[2] if label == "Nothing saved yet"]
    c.eq("greyed", greyed, [False])
    now = time.time()
    names = ["pic00.png", "my_file_name.png"] + ["pic%02d.png" % i for i in range(1, 8)] + ["clip.mp4", "pic08.png", "old.png"]
    for i, name in enumerate(reversed(names)):  # old.png oldest, pic00.png newest
        source = "clip.mp4" if name.endswith(".mp4") else "other.png"
        folder = c.env.movies if name.endswith(".mp4") else c.env.save
        path = os.path.join(folder, name)
        shutil.copy(os.path.join(c.env.files, source), path)
        os.utime(path, (now - 600 + i, now - 600 + i))
    c.capture()
    c.be.key("Control", "s")  # saving through the app renews the menu
    c.no_window()
    c.until(lambda: len(latest_snaps(c)) == 10 and latest_snaps(c)[0].startswith("Snap "), 1.5)
    listed = latest_snaps(c)
    c.ok("10 files", len(listed) == 10, len(listed))
    newest = [n for n in c.files() if n.startswith("Snap ")]
    c.ok("newest first", listed[1:] == names[:9] and listed[:1] in (newest, [n[:-4] for n in newest]),
         ", ".join(listed[:3] + ["..."] + listed[-2:]))
    c.ok("underscores kept", "my_file_name.png" in listed)
    c.be.tray_click("my_file_name.png")
    ed = c.window_editor(GREEN, "the chosen file")
    c.ok("chosen file opens", ed.pic is not None)
    c.shot("opened from Latest Snaps")


@case("TRAY-08")
def tray08(c):
    c.reset()
    c.cleanup(lambda: close_others(c))
    opened = fake_opener(c, pass_folders=True)
    c.scene()
    c.launch()
    shutil.rmtree(c.env.save)
    c.be.tray_click("Saved Snaps Folder")
    c.wait("folder made again", lambda: os.path.isdir(c.env.save))
    c.wait("opener asked", opened)
    c.eq("opened", opened(), [c.env.save])
    c.wait("file manager window", lambda: others(c), 15)
    time.sleep(2)
    c.shot("file manager")
    c.eyes("the file manager shows the save folder")


@case("TRAY-09")
def tray09(c):
    c.open()
    c.be.tray_click("Settings…")
    c.wait("settings window", lambda: settings_window(c))
    time.sleep(1.5)
    wins = c.windows()
    c.ok("only the settings window", len(wins) == 1 and wins[0]["w"] == 480, "%d windows" % len(wins))
    c.ok("title starts with DyoSnap", wins[0]["title"].startswith("DyoSnap"), wins[0]["title"])
    c.be.key("Control", "w")
    c.no_window()
    c.ok("closing leaves no window", True)


@case("TRAY-10")
def tray10(c):
    c.open()
    quit_from_tray(c)
    c.eq("tray icon", c.be.tray_item(), None)
    c.eq("dyosnap processes", pids(), [])
    c.be.key("Super", "Shift", "c")
    time.sleep(3)
    c.ok("shortcut does nothing", not c.windows())


def icon_colour(c):
    """(red, orange) pixels of the tray icon."""
    red = orange = 0
    for _, _, data in item_prop(c, "IconPixmap")[:1]:
        for i in range(0, len(data), 4):
            a, r, g, b = data[i:i + 4]
            if a > 128 and r > 170 and b < 110:
                if g < 100:
                    red += 1
                elif g < 210:
                    orange += 1
    return red, orange


def rec_state(c):
    """(ring step, paused, mm:ss in seconds) from the tray item."""
    name = item_prop(c, "IconName")
    title = item_prop(c, "ToolTip")[2]
    mins, _, secs = title.rpartition(" ")[2].partition(":")
    step = name.replace("-paused", "").rpartition("-")[2]
    return (int(step) if step.isdigit() else None), name.endswith("-paused"), \
        int(mins) * 60 + int(secs) if secs else None


@case("TRAY-11", timeout=200)
def tray11(c):
    c.open()
    c.start_recording()
    time.sleep(2)
    c.eq("menu", entries(c), REC_MENU)
    samples = []
    start = time.time()
    for at in (1, 12, 33, 71):
        time.sleep(max(0, at - (time.time() - start)))
        samples.append(rec_state(c))
    c.ok("tooltip reads DyoSnap mm:ss", all(s[2] is not None for s in samples)
         and samples[-1][2] >= 70, item_prop(c, "ToolTip")[2])
    c.ok("ring steps of 5 s, again each minute",
         all(s[2] is not None and s[0] is not None and abs(s[0] - (s[2] % 60) // 5) <= 1 for s in samples),
         " ".join("%s@%ss" % (s[0], s[2]) for s in samples))
    red, orange = icon_colour(c)
    c.ok("icon is red", red > 100 and red > orange, "red %d orange %d" % (red, orange))
    c.shot("panel while recording")
    c.stop_recording()
    c.eyes("the icon is a red dot with a ring")


@case("TRAY-12")
def tray12(c):
    c.open()
    c.start_recording()
    time.sleep(4)
    c.be.tray_click("Pause / Resume")
    time.sleep(1.5)
    first = rec_state(c)
    red, orange = icon_colour(c)
    c.shot("paused")
    time.sleep(5)
    second = rec_state(c)
    c.ok("paused: orange icon", first[1] and orange > 100 and red < 20, "red %d orange %d" % (red, orange))
    c.eq("time stands still", second[2], first[2])
    c.be.tray_click("Pause / Resume")
    time.sleep(2)
    third = rec_state(c)
    red, orange = icon_colour(c)
    c.ok("red again", not third[1] and red > 100, "red %d orange %d" % (red, orange))
    c.ok("time runs on", third[2] > second[2], third[2])
    c.be.tray_click("Finish Recording")
    c.after_recording()
    c.ok("video window", c.is_video_window(c.app_window()))
    c.eq("tray icon", item_prop(c, "IconName"), "dyosnap-tray")
    c.shot("video window and panel")
    c.eyes("the ring is orange while paused; the camera icon is back in the panel")


@case("TRAY-13")
def tray13(c):
    c.open()
    c.start_recording()
    time.sleep(3)
    c.be.tray_click("Cancel Recording")
    c.wait("recorder gone", lambda: not c.recording())
    time.sleep(2.5)
    c.ok("no video window", not c.windows())
    c.eq("video files", c.files(c.env.movies), [])
    c.eq("recordings left", [n for n in c.files(c.env.runtime) if n.startswith("rec-") and n.endswith(".mp4")], [])
    c.eq("icon", item_prop(c, "IconName"), "dyosnap-tray")
    c.eq("menu", entries(c), MENU)


def tray_off(c):
    """Turn the AppIndicator extension off; put back after the case."""
    c.keep_desktop()
    c.be.gsettings("set", "org.gnome.shell", "enabled-extensions", NO_TRAY)
    time.sleep(1.5)


@case("TRAY-14", desktops=("gnome",))
def tray14(c):
    c.reset()
    tray_off(c)
    c.scene()
    c.launch(background=False, tray=False)
    c.wait("window with the card", lambda: home_window(c))
    c.settle()
    pid = pids()
    park(c)
    c.shot("card No tray icon")
    c.eq("tray icon", c.be.tray_item(), None)
    c.open_overlay()
    c.ok("shortcut works", c.overlay() is not None)
    c.be.key("Escape")
    c.wait("overlay gone", lambda: not c.overlay())
    time.sleep(1)
    home_click(c, "turn_on", c.home())
    c.wait("tray icon", c.be.tray_item, 15)
    c.eq("same process", pids(), pid)
    time.sleep(1.5)
    c.shot("after Turn on")
    c.eyes("the card says the extension is installed; it is gone after Turn on")


@case("TRAY-18", desktops=("gnome",))
def tray18(c):
    c.reset()
    tray_off(c)
    c.scene()
    c.launch(background=False, tray=False)
    c.wait("window", lambda: home_window(c))
    c.be.key("Control", "w")
    c.no_window()
    time.sleep(1)
    c.ok("app keeps running", c.running())
    c.capture()
    c.eq("capture works", c.clip_kind(), "image 501x241")
    c.be.key("Control", "w")
    c.no_window()
    c.second()
    c.wait("window is back", lambda: home_window(c))
    c.eq("processes", len(pids()), 1)


@case("TRAY-19", desktops=("gnome",))
def tray19(c):
    c.open()
    pid = pids()
    saved = c.be.gsettings("get", "org.gnome.shell", "enabled-extensions")
    tray_off(c)
    time.sleep(3)
    c.ok("no window pops up by itself", not c.windows(), "%d windows" % len(c.windows()))
    c.home()
    park(c)
    c.shot("opened window with the card")
    c.be.gsettings("set", "org.gnome.shell", "enabled-extensions", saved)
    c.wait("icon returns", c.be.tray_item, 15)
    c.eq("same process", pids(), pid)
    c.eyes("the opened window shows the card No tray icon")


@case("TRAY-20", timeout=200)
def tray20(c):
    c.open()
    c.capture()
    c.be.key("Control", "w")
    c.no_window()
    pid = pids()
    c.be.tray_click("Settings…")
    c.wait("settings", lambda: settings_window(c))
    time.sleep(1.5)
    c.be.tray_click("Open Latest Image")
    c.wait("editor", lambda: any(w["w"] == 772 for w in c.windows()), 12)
    time.sleep(2)
    c.shot("editor with Settings")
    c.eq("same process after the editor", pids(), pid)
    for _ in range(3):
        if c.windows():
            c.be.key("Control", "w")
            time.sleep(1)
    c.no_window()
    c.be.tray_click("Settings…")
    c.wait("settings", lambda: settings_window(c))
    time.sleep(1.5)
    c.be.tray_click("Open…")
    c.dialog()
    c.dialog_enter(os.path.join(c.env.files, "clip.mp4"))
    c.wait("video window", lambda: any(w["w"] > 800 for w in c.windows()), 15)
    c.video_ready(2)
    c.shot("video window")
    c.eq("same process after the video", pids(), pid)
    c.be.tray_click("Settings…")  # in front of the video window again
    time.sleep(1.5)
    if settings_window(c):
        s = open_settings(c)
        s.click("about")
        c.until(lambda: s.title().endswith("About"), 0.8)
        c.ok("Settings stays usable", s.title() and s.title().endswith("About"), s.title())
    else:
        c.fails.append("Settings window is gone")
