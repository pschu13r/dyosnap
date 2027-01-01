"""INS: starting DyoSnap. Installing and updating are not scripted. "From Finder" is `open`,
which goes the same way through Launch Services."""
import time

import common
import images
import ui
from common import box_on, quit_app, relaunch, start_window, test_file, wait_start
from framework import APP, SAND, case


def processes(c):
    return len(c.vm.sh("pgrep -x dyosnap; true").split())


def watched(c, action):
    """Run `action` while the guest polls the window list; (ms per poll, window sizes seen)."""
    c.vm.sh('rm -f "${G:?}/watch.ready" "${G:?}/watch.stop" "${G:?}/watch.txt"\n'
            'nohup osascript -l JavaScript "$G/guest/watch.js" "$G" >"$G/watch.txt" 2>"$G/watch.err" </dev/null & true')
    c.wait("window watcher", lambda: c.vm.sh('[ -f "$G/watch.ready" ] && echo yes; true'), 30)
    try:
        action()
        time.sleep(3)
    finally:
        c.vm.sh('touch "$G/watch.stop"')
    out = c.wait("window watcher result", lambda: c.vm.sh('cat "$G/watch.txt"'), 20).split()
    c.env.log("  watcher: %s polls, %s ms each, windows %s" % (out[0], out[1], out[2:]))
    return int(out[1]), out[2:]


def menu_bar_icon(c):
    """The icon answers: a click opens the menu."""
    c.click(*ui.TRAY_ICON)
    c.wait("menu of the menu bar icon", lambda: any(w["layer"] > 0 and w["h"] > 200 and w["y"] < 30
                                                    and not w["title"] for w in c.windows()), 8)
    time.sleep(1)
    c.key("escape")
    time.sleep(1)
    c.ok("menu bar icon", True)


def app_windows(c):
    """DyoSnap's windows without its file dialog."""
    return [w for w in c.app_windows() if w["title"] != "Open"]


@case("INS-12", timeout=480)
def ins12(c):
    c.reset()
    common.forget_settings(c)
    relaunch(c)
    win = wait_start(c)
    c.eq("first start: start window with the box ticked", box_on(c, win), True)
    c.shot("first start")
    quit_app(c)
    # The second start is watched too: it shows that the watcher sees the window.
    _, sizes = watched(c, lambda: (relaunch(c), wait_start(c)))
    c.ok("the watcher sees the start window", "980x620" in sizes, " ".join(sizes))
    win = start_window(c)
    c.eq("second start: start window with the box ticked", box_on(c, win), True)
    c.shot("second start")
    c.click(*ui.at(win, *ui.HOME["start_box"]))
    c.wait("box off in the settings", lambda: c.settings().get("show_start_window") is False, 8)
    quit_app(c)
    ms, sizes = watched(c, lambda: relaunch(c))
    c.ok("box off: no window at start", not sizes, " ".join(sizes) or "none seen")
    if ms > 17:
        c.eyes("no window for a single frame: the list was only read every %d ms" % ms)
    else:
        c.note("window list read every %d ms" % ms)
    menu_bar_icon(c)
    c.shot("start with the box off")


@case("INS-13", timeout=360)
def ins13(c):
    c.open()
    c.ok("no window before", not c.app_windows())
    c.vm.sh("open %s" % APP)
    time.sleep(5)
    c.note("the second open shows %s" % (", ".join("a %dx%d window" % (w["w"], w["h"]) for w in c.app_windows())
                                          or "no window"))
    c.eq("DyoSnap processes after the second open", processes(c), 1)
    c.shot("after the second open")
    c.open_file(test_file("test.png"))
    ed = c.window_editor(SAND, "editor with test.png")
    c.ok("the PNG opens in the editor", ed.pic is not None)
    c.eq("DyoSnap processes after opening the PNG", processes(c), 1)
    ed.park()
    c.shot("editor")
    front = next((w for w in c.vm.windows() if w["layer"] == 0 and w["h"] > 0), None)
    c.ok("the editor is in front", front is not None and front["owner"] == "DyoSnap" and front == c.app_window(),
         front and front["owner"])
    c.eyes("one menu bar icon")


@case("INS-20", timeout=600)
def ins20(c):
    def start():
        c.reset()  # the box is off
        _, sizes = watched(c, lambda: relaunch(c))
        c.ok("no window at start", not sizes, " ".join(sizes) or "none seen")

    start()
    c.capture()
    clip = c.clip()
    c.ok("Command-4: the editor opens with the area", clip.size == (1001, 521) and images.share(clip, SAND) > 0.99
         and c.app_window() is not None and not start_window(c), "%dx%d" % clip.size)
    c.shot("editor")
    start()
    c.start_recording()
    c.pause(5)
    win = c.stop_recording()
    c.ok("Command-3: the video window opens", c.is_video_window(win) and len(c.app_windows()) == 1)
    path = c.recorded_file()
    info = c.video(path)
    c.ok("with the recording", info["duration"] >= 4, "%.1f s" % info["duration"])
    c.shot("video window")
    start()
    common.tray(c, "settings")
    c.wait("Settings window", c.settings_window, 15)
    time.sleep(2)
    c.ok("Settings opens alone", len(c.app_windows()) == 1, "%d windows" % len(c.app_windows()))
    c.shot("Settings")
    common.close_settings(c)
    common.tray(c, "open_picture")
    common.wait_panel(c, "open dialog")
    c.ok("the file dialog opens alone", not app_windows(c), "%d other windows" % len(app_windows(c)))
    c.shot("file dialog")
    common.panel_open(c, test_file("test.png"))
    c.window_editor(SAND, "editor with test.png")
    c.ok("the picture opens in the editor", True)


@case("INS-21", timeout=420)
def ins21(c):
    def video_window():
        win = c.app_window()
        return win if win and c.is_video_window(win) else None

    for name in ("test.png", "clip.mp4"):
        c.reset()  # the box is off; the app does not run

        def open_it():
            c.open_file(test_file(name))
            if name.endswith(".png"):
                c.window_editor(SAND, "editor with " + name)
            else:
                c.wait("video window", video_window, 40)

        _, sizes = watched(c, open_it)
        win = c.app_window()
        c.ok("%s opens" % name, win is not None and len(c.app_windows()) == 1)
        if name.endswith(".mp4"):
            # The test video has colour bars, among them magenta.
            magenta = lambda: images.find(c.screen(), lambda r, g, b: r > 180 and g < 90 and b > 180,
                                          (win["x"], win["y"] + 60, win["x"] + win["w"], win["y"] + win["h"]))[0]
            c.wait("the picture of clip.mp4 in the video window", lambda: magenta() > 500, 20)
            c.ok("the video window shows clip.mp4", True)
        if (win["w"], win["h"]) == (980, 620):
            c.eyes("%s: the window has the size of the start window" % name)
        else:
            c.ok("%s: no start window" % name, "980x620" not in sizes, " ".join(sizes))
        c.shot(name)
        if name == "test.png":
            quit_app(c)
            c.may_quit = False
