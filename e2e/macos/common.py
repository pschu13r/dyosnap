"""Steps that several sections share: the menu bar menu, the file dialogs, test files."""
import os
import subprocess
import time

import ui
from framework import CONFIG, FILES, Stop

PANEL_HOSTS = ("DyoSnap", "Open and Save Panel Service", "com.apple.appkit.xpc.openAndSavePanelService")


def tray(c, row):
    """Open the menu bar menu and choose a row."""
    c.click(*ui.TRAY_ICON)
    c.wait("menu bar menu", lambda: any(w["layer"] > 0 and w["h"] > 200 and w["y"] < 30 and not w["title"]
                                        for w in c.windows()), 8)
    time.sleep(1.5)
    c.click(ui.TRAY_X, ui.TRAY[row])


def make_files(folder):
    """The test files the cases open, made on the host."""
    os.makedirs(folder, exist_ok=True)

    def ffmpeg(*args):
        subprocess.run(["ffmpeg", "-v", "error", "-y", *args], check=True, stdin=subprocess.DEVNULL, timeout=120)

    def picture(name, size, colour, *more):
        ffmpeg("-f", "lavfi", "-i", "color=c=0x%s:s=%s" % (colour, size),
               "-vf", "drawbox=x=iw/4:y=ih/4:w=iw/4:h=ih/4:color=white:t=fill", "-frames:v", "1", *more,
               os.path.join(folder, name))

    picture("test.png", "800x600", "E8D9B0")
    picture("other.png", "640x480", "1E963C")
    picture("photo.jpg", "600x400", "6E6E6E", "-q:v", "2")
    with open(os.path.join(folder, "x.png"), "w") as f:
        f.write("this is a text file, not a picture\n")
    ffmpeg("-f", "lavfi", "-i", "testsrc=size=1280x720:rate=30", "-f", "lavfi", "-i", "sine", "-t", "5",
           "-pix_fmt", "yuv420p", os.path.join(folder, "clip.mp4"))


def test_file(name):
    return "%s/%s" % (FILES, name)


def guest_path(c, path):
    return path.replace("${HOME:?}", c.env.home).replace("$HOME", c.env.home)


def open_picture(c, name, colour=None):
    """Open a test file (or a full path) in DyoSnap and return the editor."""
    path = name if "/" in name else test_file(name)
    c.open_file(path)
    return c.window_editor(colour, "editor with %s" % name.rsplit("/", 1)[-1])


def panel(c):
    """The open or save dialog, a window that appeared next to DyoSnap's own."""
    return next((w for w in c.vm.windows() if w["owner"] in PANEL_HOSTS and w["w"] > 300
                 and w["title"] in ("Open", "Save", "Save As")), None)


def wait_panel(c, what="file dialog"):
    try:
        win = c.wait(what, lambda: panel(c), 15)
    except Stop:
        c.env.log("  windows: %s" % c.vm.windows())
        raise
    time.sleep(2)
    return win


def panel_open(c, path):
    """Choose a file in the open dialog: "Go to Folder" with the full path."""
    wait_panel(c, "open dialog")
    c.input("type", "/", "wait", 1.5, "key", "cmd+a", "type", guest_path(c, path), "wait", 1.5,
            "key", "return", "wait", 2)
    if panel(c):
        c.key("return")
    c.wait("open dialog closed", lambda: not panel(c), 15)
    time.sleep(1)


def panel_save(c, name=None, folder=None):
    """Change name and folder in the save dialog and confirm."""
    wait_panel(c, "save dialog")
    if name:
        c.input("key", "cmd+a", "type", name, "wait", 0.5)
    if folder:  # "Go to Folder" (a slash does not open it from the name field)
        c.input("key", "cmd+shift+g", "wait", 1.5, "key", "cmd+a", "type", guest_path(c, folder), "wait", 1.5,
                "key", "return", "wait", 2)
    c.key("return")
    c.wait("save dialog closed", lambda: not panel(c), 15)
    time.sleep(1)


# --- start window and Settings -------------------------------------------------------------
def start_window(c):
    """The start window (980 x 620), or None."""
    return next((w for w in c.app_windows() if (w["w"], w["h"]) == (980, 620)), None)


def wait_start(c, timeout=25):
    c.wait("start window", lambda: start_window(c), timeout)
    time.sleep(1.5)
    win = start_window(c)
    if not win:
        raise Stop("the start window closed again")
    return win


def open_start(c, settings=None):
    """reset, app with its start window."""
    c.open(dict(settings or {}, show_start_window=True))
    return wait_start(c)


def forget_settings(c):
    """After reset: no settings.json, as on a first start."""
    c.vm.sh('rm -f "%s/settings.json"' % CONFIG)


def relaunch(c):
    c.launch()
    c.may_quit = False


def show_start(c):
    """Start the app again with its own settings and the start window."""
    data = c.settings()
    data["show_start_window"] = True
    c.stop_app()
    c.write_settings(data)
    relaunch(c)
    return wait_start(c)


def quit_app(c):
    """"Quit DyoSnap" of the menu bar menu."""
    tray(c, "quit")
    c.may_quit = True
    c.wait("DyoSnap gone", lambda: not c.running(), 15)


def prefs(win, name):
    """Screen position of a control of the Settings window."""
    dx, dy = ui.PREFS.get(name) or ui.PREFS_TABS[name]
    return win["x"] + dx, win["y"] + dy


def press(c, win, name, seconds=1.0):
    c.click(*prefs(win, name))
    time.sleep(seconds)


def open_settings(c, tab="general"):
    """Settings from the menu bar (if not open), on `tab`. The window has to be in front."""
    if not c.settings_window():
        tray(c, "settings")
        c.wait("Settings window", c.settings_window, 15)
        time.sleep(1.5)
    press(c, c.settings_window(), tab)
    return c.settings_window()


def close_settings(c):
    """With its close button: Command-W would go to whatever window has the keys."""
    press(c, c.settings_window(), "close")
    c.wait("Settings closed", lambda: not c.settings_window(), 10)
    time.sleep(0.5)


def scroll_settings(c, win, pixels):
    """Negative scrolls down."""
    c.input("move", win["x"] + 240, win["y"] + 400)
    for _ in range(3):
        c.input("scroll", pixels // 3, 0, "wait", 0.3)
    time.sleep(1.5)


def blue(p):
    return p[2] > 180 and p[0] < 120


def switch_on(c, win, name):
    """State of a switch: the left end of its track is blue when on, the white knob when off."""
    c.move(20, 620)  # no hover look
    time.sleep(0.5)
    x, y = prefs(win, name)
    p = c.screen().pixel(x - 12, y)
    if blue(p):
        return True
    if min(p) > 225:
        return False
    raise Stop("no switch at %s: colour %s" % (name, p))


def box_on(c, win):
    """State of the box "Show this window at every start" of the start window."""
    c.move(20, 620)
    time.sleep(0.5)
    img = c.screen()
    x, y = ui.at(win, *ui.HOME["start_box"])
    inside, edge = img.pixel(x - 5, y - 5), img.pixel(x - 8, y)
    if blue(inside):
        return True
    if max(abs(inside[i] - edge[i]) for i in range(3)) < 30:
        raise Stop("no checkbox on the start window: colour %s" % (inside,))
    return False
