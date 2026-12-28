"""Helpers shared by the cases after block 1: Settings, home window, video window, the
program that opens links and files, and folder dialogs."""
import os
import time

import images
import ui
from framework import Stop, user_dir

WINDOW_W = 480  # the Settings window


def settings_window(c):
    return next((w for w in c.windows() if w["w"] == WINDOW_W), None)


def home_window(c):
    return next((w for w in c.windows() if w["w"] == 980), None)


def point(c, win, x, y):
    """Screen position of a point in a window's content."""
    return win["x"] + x, win["y"] + ui.TITLE[c.be.name] + y


def home_click(c, name, win=None, button="left"):
    win = win or home_window(c) or c.home()
    c.be.click(*ui.at(c.be.name, win, *ui.HOME[name]), button=button)


def open_home(c):
    """The home window, with the pointer off it."""
    win = c.home()
    park(c)
    return win


def park(c):
    c.be.move(20, 620)
    time.sleep(0.3)


class Settings:
    def __init__(self, c, win):
        self.c = c
        self.be = c.be
        self.win = win

    def at(self, name):
        return point(self.c, self.win, *ui.SETTINGS[name])

    def click(self, name, wait=0.8):
        """Back when the window has redrawn, after `wait` seconds at the latest. What a click
        does outside the window (a file, a dialog) is waited for by the case."""
        self.c.act(lambda: self.be.click(*self.at(name)), wait, self.win)

    def scroll(self, steps=25):
        self.be.scroll(*point(self.c, self.win, 240, 400), steps)

    def title(self):
        win = settings_window(self.c)
        return win["title"] if win else None

    def shot(self, label):
        park(self.c)
        self.c.settle()
        return self.c.shot(label)


def open_settings(c, tab="general"):
    """Settings with Ctrl+, from the home window (opened if needed)."""
    if not settings_window(c):
        if not c.windows():
            c.home()
        time.sleep(0.5)
        c.be.key("Control", ",")
        c.wait("settings window", lambda: settings_window(c), 10)
        c.settle()
    s = Settings(c, settings_window(c))
    if tab != "general":
        s.click(tab)
    return s


def fake_opener(c, pass_folders=False):
    """Make xdg-open of the app write what it is asked to open into a log. With
    `pass_folders` folders are also really opened. Call before launch()."""
    folder = os.path.join(c.env.tmp, "bin")
    os.makedirs(folder, exist_ok=True)
    log = os.path.join(c.env.tmp, "opened.log")
    if os.path.exists(log):
        os.unlink(log)
    path = os.path.join(folder, "xdg-open")
    with open(path, "w") as f:
        f.write('#!/bin/sh\nprintf "%%s\\n" "$1" >> "%s"\n' % log)
        if pass_folders:
            f.write('[ -d "$1" ] && PATH=/usr/bin:/bin exec /usr/bin/xdg-open "$1"\n')
    os.chmod(path, 0o755)
    c.app_vars["PATH"] = folder + ":/usr/local/bin:/usr/bin:/bin"

    def opened():
        try:
            with open(log) as f:
                return f.read().split("\n")[:-1]
        except OSError:
            return []
    return opened


def others(c):
    """Windows of other programs (file manager, image viewer), without dialogs of the test."""
    return [w for w in c.be.windows()
            if w["title"] not in ("E2E scene", "") and "dyosnap" not in w["cls"].lower()
            and w["cls"] not in ("plasmashell", "e2e.scene") and w["kind"] != "notification" and w["w"] > 0]


def close_others(c):
    for w in others(c):
        c.be.close_window(w)
    time.sleep(1)


def choose_folder(c, path):
    """Pick a folder in the desktop's folder dialog."""
    os.makedirs(path, exist_ok=True)
    win = c.dialog()
    if c.be.name == "gnome":
        c.be.key("Control", "l")
        time.sleep(0.6)
        c.be.type(path)
        c.be.key("Return")
        time.sleep(2)
        win = c.dialog_window() or win
        c.be.click(win["x"] + win["w"] - 69, win["y"] + win["h"] - 35)  # Select
    else:
        c.be.click(win["x"] + 500, win["y"] + win["h"] - 60)  # the path field
        c.be.key("Control", "a")
        c.be.type(path)
        time.sleep(0.6)
        c.be.key("Return")
        time.sleep(1.5)
        if c.dialog_window() and c.dialog_window()["title"] == win["title"]:
            c.be.click(win["x"] + win["w"] - 140, win["y"] + win["h"] - 22)  # OK
    c.wait("folder dialog closed", lambda: not any(w["title"] == win["title"] for w in c.be.windows()), 10)
    time.sleep(1)


def shortcut_dialog(c):
    """The desktop's dialog for new global shortcuts, if it shows one."""
    return next((w for w in c.be.windows() if "shortcut" in (w["title"] + w["cls"]).lower()), None)


def confirm_shortcuts(c, timeout=6):
    """Accept the desktop's dialog for new global shortcuts. False if none came."""
    try:
        win = c.wait("shortcut dialog", lambda: shortcut_dialog(c), timeout)
    except Stop:
        return False
    time.sleep(1.5)
    c.shot("shortcut dialog")
    if c.be.name == "gnome":
        c.be.click(win["x"] + win["w"] - 39, win["y"] + 23)  # Add
    else:
        c.be.key("Return")
    time.sleep(2)
    return True


# --- recording and video -----------------------------------------------------------
def record(c, seconds):
    """Record the default frame and stop with the shortcut; returns the video window."""
    c.start_recording()
    time.sleep(seconds)  # the length of the video
    return ui.Video(c, c.stop_recording())


def video_window(c, what="video window", timeout=20):
    win = c.wait(what, lambda: (not c.overlay()) and next(
        (w for w in c.windows() if w["w"] > 500 and w["w"] < 1900 and c.is_video_window(w)), None), timeout)
    c.video_ready(2)
    c.settle()
    return ui.Video(c, c.app_window() or win)


def open_video(c, path):
    c.second(path)
    return video_window(c, "video window with %s" % os.path.basename(path))


def clip_path(c):
    return os.path.join(c.env.files, "clip.mp4")


def videos(c, ext=".mp4"):
    return [n for n in c.files(c.env.movies) if n.endswith(ext)]


def picture_of(c, video):
    """The picture part of the video window as it is now."""
    return c.screen().crop(video.picture())


def moves(c, video, gap=1.5):
    """Whether the picture of the video changes."""
    first = picture_of(c, video)
    time.sleep(gap)
    return images.differing(first, picture_of(c, video)) > 300


def quit_from_tray(c):
    c.may_quit = True
    c.be.tray_click("Quit")
    c.wait("DyoSnap gone", lambda: not c.running(), 10)
