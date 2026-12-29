"""INS: starting DyoSnap. Installing packages is not scripted."""
import os
import time

from backend import run
from common import (home_click, home_window, open_home, quit_from_tray, record, settings_window,
                    video_window)
from framework import BLUE, SAND, Stop, case


def pids():
    return run(["pgrep", "-x", "dyosnap"]).stdout.decode().split()


def tray_items(c):
    items = c.be.prop("org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher",
                      "org.kde.StatusNotifierWatcher", "RegisteredStatusNotifierItems")
    found = 0
    for item in items:
        name, _, path = item.partition("/")
        try:
            ident = c.be.prop(name, "/" + path if path else "/StatusNotifierItem",
                              "org.kde.StatusNotifierItem", "Id")
        except Exception:
            continue
        found += "dyosnap" in ident.lower()
    return found


def close_all(c):
    for _ in range(4):
        if c.windows():
            c.be.key("Control", "w")
            time.sleep(0.8)
    c.no_window()


def never_a_window(c, seconds=4):
    end = time.time() + seconds
    while time.time() < end:
        if c.windows():
            return False
        time.sleep(0.1)
    return True


@case("INS-11")
def ins11(c):
    c.reset()
    outputs = []
    for running in (False, True):
        if running:
            c.launch()
        for flag in ("--version", "-V"):
            p = run([c.env.bin, flag], env=dict(os.environ, **c.be.app_env()), timeout=5)
            outputs.append((p.returncode, p.stdout.decode().strip()))
    c.ok("both print the version and exit", len(set(outputs)) == 1 and outputs[0][0] == 0
         and outputs[0][1].startswith("DyoSnap "), outputs[0][1])
    time.sleep(1)
    c.ok("no window", not c.windows())
    c.eq("tray icons", tray_items(c), 1)
    c.eyes("the version is the one under Settings > About")


@case("INS-12")
def ins12(c):
    c.reset()
    c.scene()
    for start in (1, 2):
        c.may_quit = False
        c.launch(background=False)
        c.wait("start %d shows the window" % start, lambda: home_window(c))
        c.settle()
        c.shot("start %d" % start)
        if start == 1:
            quit_from_tray(c)
    win = home_window(c)
    home_click(c, "start_box", win)
    c.until(lambda: c.settings().get("show_start_window") is False, 1.2)
    c.eq("box off", c.settings().get("show_start_window"), False)
    quit_from_tray(c)
    c.may_quit = False
    c.launch(background=False, tray=False)
    c.ok("start with the box off: no window at all", never_a_window(c))
    c.ok("tray icon", c.be.tray_item() is not None)
    c.eyes("the box is ticked in the first two pictures")


@case("INS-13")
def ins13(c):
    c.open()
    start = time.time()
    rc = c.second()
    c.ok("the command returns at once", rc == 0 and time.time() - start < 3, "%.1f s" % (time.time() - start))
    c.wait("window", lambda: home_window(c))
    time.sleep(1.5)
    c.shot("window")
    c.eq("processes", len(pids()), 1)
    c.eq("tray icons", tray_items(c), 1)
    c.eyes("the window is in front")


@case("INS-14")
def ins14(c):
    c.open()
    c.eq("--background returns", c.second("--background"), 0)
    time.sleep(2.5)
    c.ok("nothing opens", not c.windows())
    c.second(os.path.join(c.env.files, "test.png"))
    ed = c.window_editor(SAND)
    c.ok("the PNG opens in the running app", ed.pic is not None)
    c.eq("processes", len(pids()), 1)


@case("INS-20", timeout=260)
def ins20(c):
    off = {"show_start_window": False}

    def start():
        c.reset(off)
        c.scene()
        c.launch(background=False)
        c.ok("no start window", never_a_window(c, 3.5))  # watched from the start of the app

    start()
    c.capture()
    c.ok("capture opens the editor", not home_window(c))
    start()
    record(c, 5)
    c.ok("recording opens the video window", len(c.windows()) == 1)
    start()
    c.be.tray_click("Settings…")
    c.wait("settings", lambda: settings_window(c))
    time.sleep(1.5)
    c.eq("Settings alone", len(c.windows()), 1)
    c.be.key("Control", "w")
    c.no_window()
    c.be.tray_click("Open…")
    c.dialog()
    c.ok("file dialog alone", not c.windows())
    c.dialog_enter(os.path.join(c.env.files, "test.png"))
    ed = c.window_editor(SAND)
    c.ok("the picture opens", ed.pic is not None)


@case("INS-21")
def ins21(c):
    for name in ("test.png", "clip.mp4"):
        c.reset({"show_start_window": False})
        c.scene()
        c.launch(os.path.join(c.env.files, name), background=False)
        if name == "test.png":
            c.window_editor(SAND)
        else:
            video_window(c)
        time.sleep(1)
        c.eq("%s: one window, no start window" % name, len(c.windows()), 1)
        c.shot(name)
        c.stop_app()
    c.launched = False
    c.eyes("the file manager was not used: DyoSnap was started with the file")
