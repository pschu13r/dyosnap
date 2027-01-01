"""KEY: global shortcuts. Keys that the desktop manages are changed where it stores them."""
import os
import time

import images
import ui
from common import (choose_folder, confirm_shortcuts, open_settings, park, settings_window)
from framework import AREA, BLUE, GREEN, H, SNAP_NAME, Stop, W, case


def tray_key(c, label):
    for _, text, props in c.be.tray_menu()[2]:
        if text == label:
            return "+".join(props["shortcut"][0]) if props.get("shortcut") else ""
    return None


def settings_keys(c, label):
    """The shortcut list at the end of the Screenshots tab."""
    s = open_settings(c, "screenshots")
    s.scroll()
    s.shot(label)
    return s


@case("KEY-01")
def key01(c):
    c.open()
    for key, name in (("c", "screenshot"), ("v", "record")):
        c.open_overlay(key)
        c.shot("%s overlay" % name)
        c.ok("Super+Shift+%s opens an overlay over the other app" % key.upper(), c.overlay() is not None)
        c.be.key("Escape")
        c.no_window()
    c.eyes("first the screenshot overlay, then the record overlay, both in front")


@case("KEY-02")
def key02(c):
    c.open()
    c.set_marker()
    c.be.key("Super", "Shift", "f")
    c.wait("picture", c.clip_is_image)
    c.wait_window()
    c.eq("F takes the screen", c.clip_kind(), "image %dx%d" % (W, H))
    c.be.key("Control", "w")
    c.no_window()
    c.set_marker()
    start = time.time()
    c.be.key("Super", "Shift", "t")
    c.wait("timed picture", c.clip_is_image, 15)
    took = time.time() - start
    c.ok("T takes it after 5 s", 4.5 <= took <= 8, "%.1f s" % took)
    c.wait_window()
    c.be.key("Control", "w")
    c.no_window()
    c.be.key("Super", "Shift", "e")
    ed = c.window_editor(BLUE, "Open Latest Image")
    c.ok("E opens the latest picture", ed.pic is not None)


@case("KEY-03")
def key03(c):
    c.open()
    c.capture()
    c.be.key("Control", "w")
    c.no_window()
    c.set_marker()
    c.be.key("Super", "Shift", "g")
    c.wait_window()
    c.wait("picture", c.clip_is_image)
    c.eq("G takes the same area without choosing", c.clip_kind(), "image 501x241")
    c.be.key("Control", "w")
    c.no_window()
    c.be.key("Super", "Shift", "w")
    if c.be.name == "kde":
        c.wait("overlay", c.overlay)
        c.be.move(600, 300)
        c.settle()
    else:
        c.window_picker()
    c.shot("window capture")
    c.be.key("Escape")
    time.sleep(1.5)
    c.eyes("W started window capture")


def give_clipboard_key(c):
    c.keep_desktop()
    c.be.set_shortcut("clipboard", "<Super><Shift>b")
    c.until(lambda: tray_key(c, "Open from Clipboard") == "Super+Shift+b", 2)


@case("KEY-04")
def key04(c):
    c.open()
    give_clipboard_key(c)
    c.ok("tray data shows the new key", tray_key(c, "Open from Clipboard") == "Super+Shift+b",
         tray_key(c, "Open from Clipboard") or "no key")
    settings_keys(c, "Settings after the change")
    c.close_windows()
    with open(os.path.join(c.env.files, "other.png"), "rb") as f:
        c.be.clip_set(f.read(), "image/png")
    time.sleep(0.8)
    c.be.key("Super", "Shift", "b")
    ed = c.window_editor(GREEN, "editor with the clipboard picture")
    c.ok("the key opens the picture", ed.pic is not None)
    c.eyes("Settings show Super+Shift+B for Open from clipboard")


@case("KEY-08")
def key08(c):
    c.open()
    c.keep_desktop()
    c.be.set_shortcut("area", None)
    c.until(lambda: tray_key(c, "Capture Area") == "", 2)
    c.eq("tray key of Capture Area", tray_key(c, "Capture Area"), "")
    settings_keys(c, "Settings without the key")
    c.close_windows()
    c.be.key("Super", "Shift", "c")
    time.sleep(3)
    c.ok("the key does nothing", not c.windows())
    c.eyes("Settings show Not set for Capture area")


def add_work_folder(c, key="<Super><Shift>b"):
    """Add the folder "Work" in Settings, confirm the desktop's dialog and give it a key."""
    work = os.path.join(c.env.files, "Work")
    c.clear_folder(work)
    s = open_settings(c, "screenshots")
    s.click("add_folder", 2)
    choose_folder(c, work)
    asked = confirm_shortcuts(c)
    c.wait("folder in the settings", lambda: c.settings().get("extra_dirs"), 8)
    action = "folder%d" % c.settings()["extra_dirs"][0]["id"]
    time.sleep(1.5)
    c.be.set_shortcut(action, key)
    time.sleep(2)
    return work, asked


@case("KEY-10", timeout=200)
def key10(c):
    c.open()
    c.keep_desktop()
    work, asked = add_work_folder(c)
    c.ok("the desktop asked to confirm the new shortcut", asked)
    c.close_windows()
    c.watch_notifications()
    c.set_marker()
    if not c.act_until(lambda: c.be.key("Super", "Shift", "b"), c.overlay, 5):
        raise Stop("the shortcut does not open the overlay")
    c.settle()
    c.be.drag(*AREA)
    path = c.wait_file(work)
    c.saved_notification(path)
    name = os.path.basename(path)
    c.ok("file in Work", name.startswith("Snap ") and name.endswith(".png"), name)
    c.wait("picture on the clipboard", c.clip_is_image)
    time.sleep(1.5)
    c.ok("no editor", not c.windows())
    c.eyes("the shortcut dialog listed the old keys unchanged (GNOME) or only the new action (KDE)")


@case("KEY-13")
def key13(c):
    c.open()
    c.capture()
    c.be.key("Control", ",")
    c.wait("settings", lambda: settings_window(c))
    c.ok("Settings opens from the editor", True)
