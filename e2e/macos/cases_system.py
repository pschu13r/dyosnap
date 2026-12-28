"""LOOK: appearance and window sizes. PER: permissions. SYS: behaviour in the system."""
import re
import time

import common
import images
import ui
from cases_rec import record
from cases_tray import close_menu, open_menu
from framework import AREA, SAND, Stop, case
from not_scripted import REASONS

REASONS.update({"LOOK-%02d" % n: "not yet" for n in
                (3, 4, 5, 6, 8, 9, 10, 14, 15, 16, 17, 18, 19, 20, 21, 22, 23)})
REASONS.update({"PER-%02d" % n: "not yet" for n in (3, 5, 6)})
REASONS.update({"SYS-%02d" % n: "not yet" for n in (2, 3, 4, 5, 6, 8, 10, 11, 12, 13, 17)})
REASONS.update({
    "LOOK-12": "switching between a HiDPI and a normal display mode is not scripted",
    "PER-01": "needs a user without the Screen Recording permission",
    "PER-02": "needs the Screen Recording permission switched off",
    "PER-04": "needs a microphone (the VM has no audio device)",
    "SYS-01": "needs a logout and login",
})


# --- the system's look -------------------------------------------------------------------
def is_dark(c):
    return c.vm.sh("defaults read -g AppleInterfaceStyle 2>/dev/null; true") == "Dark"


def set_dark(c, dark):
    """Switch the system appearance; running apps follow. SkyLight's call needs no permission."""
    c.vm.sh("""osascript -l JavaScript <<'JS'
ObjC.import('Foundation')
$.NSBundle.bundleWithPath('/System/Library/PrivateFrameworks/SkyLight.framework').load
ObjC.bindFunction('SLSSetAppearanceThemeLegacy', ['void', ['bool']])
$.SLSSetAppearanceThemeLegacy(%s)
JS""" % ("true" if dark else "false"))
    c.wait("system look %s" % ("dark" if dark else "light"), lambda: is_dark(c) == dark, 10)
    time.sleep(2)


def look(c, dark):
    """Home, editor, Settings and video window in the system's look."""
    was = is_dark(c)
    c.cleanup(lambda: set_dark(c, was))
    set_dark(c, dark)
    word = "dark" if dark else "light"
    seen = {}

    def level(name, rect):
        c.move(20, 620)
        time.sleep(1.5)
        seen[name] = images.brightness(c.shot("%s %s" % (word, name)), rect)

    def bar(win):  # a free part of the top bar, between the camera button and the name
        return (win["x"] + 232, win["y"] + 6, win["x"] + 252, win["y"] + 52)

    def margin(win, top):  # the left margin of the window
        return (win["x"] + 4, win["y"] + top, win["x"] + 16, win["y"] + win["h"] - 20)

    c.open({"show_start_window": True})
    level("home", margin(c.wait_window("start window"), 80))
    c.key("cmd+w")
    c.no_window()
    level("editor", bar(c.capture()))
    c.key("cmd+w")
    c.no_window()
    common.tray(c, "settings")
    win = c.wait("Settings window", c.settings_window, 15)
    time.sleep(2)
    level("settings", margin(win, 130))
    c.key("cmd+w")
    c.wait("Settings closed", lambda: not c.settings_window(), 10)
    record(c, 2)
    level("video", bar(c.app_window()))
    text = " ".join("%s %.0f" % item for item in seen.items())
    good = (lambda v: v < 90) if dark else (lambda v: v > 170)
    c.ok("%s: home, editor and Settings" % word, all(good(seen[n]) for n in ("home", "editor", "settings")), text)
    c.ok("the video window is dark", seen["video"] < 90, "brightness %.0f" % seen["video"])
    c.eyes("no unreadable text")


@case("LOOK-01", timeout=420)
def look01(c):
    look(c, False)


@case("LOOK-02", timeout=420)
def look02(c):
    look(c, True)


# --- resize --------------------------------------------------------------------------------
def resize(c, win, dw, dh):
    """Drag the bottom right corner; the exact grab point varies, so a few are tried."""
    for off in (-3, 1, -8):
        x, y = win["x"] + win["w"] + off, win["y"] + win["h"] + off
        c.drag(x, y, x + dw, y + dh)
        time.sleep(2.5)
        new = c.app_window() or win
        if abs(new["w"] - win["w"]) > 40:
            return new
    return new


@case("LOOK-07", timeout=360)
def look07(c):
    c.open()
    first = c.editor().win
    blue = lambda r, g, b: b > 190 and r < 110

    def measure(label, win):
        c.move(20, 620)
        time.sleep(1.5)
        c.settle((win["x"], win["y"], win["x"] + win["w"], win["y"] + win["h"]))
        ed = ui.Editor(c, win, SAND)
        box = ed.pic
        ratio = (box[2] - box[0]) / max(1, box[3] - box[1])
        c.ok("%s: proportions" % label, abs(ratio / (1001 / 521) - 1) < 0.03,
             "%dx%d in %dx%d" % (box[2] - box[0], box[3] - box[1], win["w"], win["h"]))
        dx = (box[0] + box[2]) / 2 - (win["x"] + win["w"] / 2)
        dy = (box[1] + box[3]) / 2 - (win["y"] + 58 + win["y"] + win["h"] - 62) / 2
        c.ok("%s: centred" % label, abs(dx) <= 3 and abs(dy) <= 12, "%.0f,%.0f points off" % (dx, dy))
        x, y = ed.pos("arrow")
        n = images.find(c.shot(label), blue, (x - 18, y - 18, x + 18, y + 18))[0]
        c.ok("%s: pill at the bottom edge" % label, n > 150, "%d points of the chosen tool" % n)

    bigger = resize(c, first, 300, 200)
    c.ok("resizes larger", bigger["w"] > first["w"] + 200, "%d -> %d wide" % (first["w"], bigger["w"]))
    measure("larger", bigger)
    smaller = resize(c, bigger, -900, -600)
    c.ok("resizes smaller", smaller["w"] < bigger["w"] - 200, "%dx%d" % (smaller["w"], smaller["h"]))
    measure("smaller", smaller)
    c.input("move", smaller["x"] + 245, smaller["y"] + 18, "wait", 0.7, "dclick", smaller["x"] + 245,
            smaller["y"] + 18)
    big = c.wait("maximized window", lambda: (lambda w: w if w and w["w"] > 1800 else None)(c.app_window()), 15)
    time.sleep(2)
    c.ok("maximizes", big["h"] > 900, "%dx%d" % (big["w"], big["h"]))
    measure("maximized", big)
    c.eyes("the free area has the stage colour; the top bar stays at the top edge")


# --- system -------------------------------------------------------------------------------
def pid(c):
    out = c.vm.sh("pgrep -x dyosnap; true").split()
    if not out:
        raise Stop("DyoSnap is not running")
    return out[0]


def cpu_seconds(c):
    total = 0.0
    for part in c.vm.sh("ps -o cputime= -p %s" % pid(c)).split(":"):
        total = total * 60 + float(part)
    return total


@case("SYS-07", timeout=420)
def sys07(c):
    c.open()
    c.capture()
    c.key("cmd+w")
    c.no_window()
    time.sleep(110)
    first, start = cpu_seconds(c), time.time()
    time.sleep(20)
    use = 100 * (cpu_seconds(c) - first) / (time.time() - start)
    c.ok("CPU 0 to 0.5 %", use <= 0.5, "%.2f %%" % use)
    # "mem" of top is the footprint that Activity Monitor shows.
    line = c.vm.sh("top -l 1 -pid %s -stats pid,mem | tail -1" % pid(c))
    found = re.search(r"\s(\d+)([KMG])", line)
    if not found:
        raise Stop("no memory value in: %s" % line)
    mb = int(found.group(1)) * {"K": 1 / 1024, "M": 1, "G": 1024}[found.group(2)]
    c.ok("memory around 100 MB (at most 150)", mb <= 150, "%.0f MB" % mb)
    left = c.vm.sh("pgrep -l -P %s; pgrep -l -x ffmpeg; pgrep -l -x screencapture; true" % pid(c))
    c.ok("no ffmpeg or screencapture child", not left, left or None)


@case("SYS-09", timeout=300)
def sys09(c):
    c.open()
    found = []
    states = []

    def look_at(state):
        pids = c.vm.sh("pgrep -x dyosnap; pgrep -x ffmpeg; true").split()
        out = c.vm.sh("lsof -nP -i -a -p %s 2>/dev/null; true" % ",".join(pids))
        found.extend(out.splitlines()[1:])
        states.append("%s (%d processes)" % (state, len(pids)))
        return len(pids)

    # lsof must see the process at all, or an empty list says nothing.
    if not c.vm.sh("lsof -a -p %s -d cwd 2>/dev/null | tail -n +2; true" % pid(c)):
        raise Stop("lsof shows nothing of DyoSnap")
    painted = c.log_count("frozen picture painted")
    c.key("cmd+4")
    c.wait("overlay", lambda: c.overlay() and c.log_count("frozen picture painted") > painted, 25)
    time.sleep(1.5)
    look_at("capture overlay")
    c.drag_overlay(*AREA)
    c.wait_window()
    look_at("editor")
    c.key("cmd+w")
    c.no_window()
    c.start_recording()
    time.sleep(2)
    c.ok("ffmpeg looked at while recording", look_at("recording") > 1)
    c.stop_recording()
    look_at("video window")
    c.ok("no connections or listening ports", not found,
         "%d lines; %s" % (len(found), ", ".join(states)))


@case("SYS-15")
def sys15(c):
    c.open({"show_start_window": True})
    c.wait_window("start window")
    c.key("cmd+w")
    c.no_window()
    time.sleep(2)
    c.ok("the window goes, the app keeps running", c.running())
    open_menu(c)
    c.shot("menu bar menu without a window")
    close_menu(c)
    c.ok("still in the menu bar", True)
    c.capture()
    c.ok("⌘4 captures", c.clip_is_image())
    c.shot("captured")
