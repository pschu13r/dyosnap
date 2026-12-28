"""SYS: how DyoSnap behaves in the system."""
import json
import os
import re
import stat
import time

import images
import ui
from backend import run
from common import (home_click, home_window, open_home, open_settings, park, quit_from_tray,
                    settings_window)
from framework import AREA, BLUE, H, SNAP_NAME, Stop, W, case


def pid(c):
    out = run(["pgrep", "-x", "dyosnap"]).stdout.decode().split()
    if not out:
        raise Stop("DyoSnap is not running")
    return int(out[0])


def memory(c):
    """Resident memory in MB."""
    with open("/proc/%d/status" % pid(c)) as f:
        return int(re.search(r"VmRSS:\s+(\d+)", f.read()).group(1)) // 1024


def cpu(c, seconds=10):
    """CPU use of the app in percent of one core, over some seconds."""
    def ticks():
        with open("/proc/%d/stat" % pid(c)) as f:
            fields = f.read().rpartition(") ")[2].split()
        return int(fields[11]) + int(fields[12])
    first = ticks()
    time.sleep(seconds)
    return (ticks() - first) * 100.0 / os.sysconf("SC_CLK_TCK") / seconds


@case("SYS-03")
def sys03(c):
    c.keep_desktop()
    c.open({"after_capture": "SaveAndCopy"})
    c.watch_notifications()
    c.open_overlay()
    c.be.drag(*AREA)
    path = c.wait_file(c.env.save)
    c.saved_notification(path)
    time.sleep(1)
    c.shot("notification")
    c.ok("still there after a second", any("Saved" in b for b in c.be.banners()) if c.be.name == "gnome"
         else bool(c.be.banners()))
    c.be.clear_banners()
    c.be.do_not_disturb(True)
    c.cleanup(lambda: c.be.do_not_disturb(False))
    time.sleep(2)
    c.open_overlay()
    c.be.drag(*AREA)
    c.wait("second file", lambda: len(c.files()) == 2)
    time.sleep(1.5)
    c.shot("Do Not Disturb")
    c.ok("the file is still saved", len(c.files()) == 2)
    c.eyes("first picture: the Saved banner; second: no banner during Do Not Disturb")


@case("SYS-07", timeout=260)
def sys07(c):
    c.open()
    c.capture()
    c.be.key("Control", "w")
    c.no_window()
    c.be.input_close()
    time.sleep(110)
    use = cpu(c)
    c.ok("CPU about 0 %", use < 2, "%.1f %%" % use)
    c.note("memory %d MB" % memory(c))
    c.eq("ffmpeg processes", c.ffmpeg_count(), 0)
    c.shot("panel after two idle minutes")
    c.eyes("no screen sharing indicator; compare the memory value with the last release")


@case("SYS-08", timeout=420)
def sys08(c):
    c.open({"after_capture": "CopyOnly"})
    for name in c.files(c.env.runtime):
        if name.startswith("rec-"):
            os.unlink(os.path.join(c.env.runtime, name))
    used = []
    for block in range(4):
        for _ in range(5):
            c.set_marker()
            c.be.key("Super", "Shift", "f")
            c.wait("picture", c.clip_is_image, 15)
            time.sleep(0.5)
        if block:
            c.start_recording()
            time.sleep(2)
            c.stop_recording()
            c.be.key("Control", "w")
            c.no_window()
        if block == 2:
            c.start_recording()
            time.sleep(2)
            c.stop_recording()
            c.be.key("Control", "w")
            c.no_window()
            c.start_recording()
            time.sleep(2)
            c.stop_recording()
            c.be.key("Control", "w")
            c.no_window()
        time.sleep(3)
        used.append(memory(c))
    c.ok("no steady memory growth", used[-1] - used[1] < 40, "%s MB after each 5 captures" % used)
    c.eq("ffmpeg processes", c.ffmpeg_count(), 0)
    left = c.files(c.env.runtime)
    logs = [n for n in left if n.startswith("rec-") and n.endswith(".log")]
    other = [n for n in left if n not in logs]
    kinds = sorted(re.sub(r"-[\d-]+", "", n) for n in other)
    c.ok("no pile of temp files or pipes", len(other) <= 4, "besides recorder logs: %s" % (", ".join(kinds) or "none"))
    if logs:
        c.eyes("%d rec-*.log files stay in the runtime folder, one per recording: does that count?" % len(logs))
    mode = stat.S_IMODE(os.stat(c.env.runtime).st_mode)
    c.eq("folder mode", oct(mode), oct(0o700))


@case("SYS-09")
def sys09(c):
    c.open()
    time.sleep(1.5)  # watched for connections: the app has been up for a while

    def sockets():
        p = run(["sudo", "-n", "ss", "-tunap"])
        if p.returncode:
            raise Stop("sudo ss failed")
        return [line for line in p.stdout.decode().splitlines() if "dyosnap" in line or "ffmpeg" in line]

    seen = []
    c.open_overlay()
    seen += sockets()
    c.be.drag(*AREA)
    c.wait_window()
    seen += sockets()
    c.be.key("Control", "w")
    c.no_window()
    c.start_recording()
    time.sleep(2)
    seen += sockets()
    c.stop_recording()
    seen += sockets()
    c.ok("no connections or listening ports", not seen, "%d lines" % len(seen))


@case("SYS-10")
def sys10(c):
    c.open()
    c.capture()
    lines = c.app_log().splitlines()
    stamped = [l for l in lines if re.match(r"\d{4}-\d\d-\d\d \d\d:\d\d:\d\d", l)]
    c.ok("log has time stamped lines", lines and len(stamped) == len(lines), "%d of %d" % (len(stamped), len(lines)))
    c.ok("no crash.log", not os.path.exists(os.path.join(c.env.state, "crash.log")))


@case("SYS-11")
def sys11(c):
    c.open()
    path = os.path.join(c.env.state, "dyosnap.log")
    c.stop_app()
    with open(path, "a") as f:
        f.write("2000-01-01 00:00:00 e2e filler line\n" * 33000)
    before = os.path.getsize(path)
    c.log_start = 0
    c.launch()
    c.until(lambda: os.path.getsize(path) < 100 * 1024, 1)
    after = os.path.getsize(path)
    c.ok("the log starts over", before > 1024 * 1024 and after < 100 * 1024, "%d -> %d bytes" % (before, after))


@case("SYS-12")
def sys12(c):
    c.open()
    ed = c.editor()
    ed.click("chip")
    c.until(lambda: c.settings().get("format") == "Jpg", 1.5)
    quit_from_tray(c)
    c.eq("the change is kept", c.settings().get("format"), "Jpg")
    with open(os.path.join(c.env.config, "settings.json"), "w") as f:
        f.write("{not json")
    c.may_quit = False
    c.launch()
    c.ok("starts", c.running())
    for _ in c.windows():
        c.be.key("Control", "w")
        time.sleep(0.8)
    ed = None
    c.open_overlay()
    c.be.drag(*AREA)
    c.wait_window()
    c.be.key("Control", "s")
    c.no_window()
    names = c.files()
    c.ok("defaults: a PNG with the default name", len(names) == 1
         and re.fullmatch(SNAP_NAME + r"\.png", names[0]) is not None, ", ".join(names))


@case("SYS-13")
def sys13(c):
    c.open()
    c.start_recording()
    time.sleep(2)
    c.home()
    c.may_quit = True
    c.act(lambda: home_click(c, "more"), 0.8, home_window(c))
    win = home_window(c)
    c.be.click(ui.at(c.be.name, win, *ui.HOME["more"])[0] - 90, win["y"] + ui.TITLE[c.be.name] + ui.HOME_MORE["quit"])
    c.wait("DyoSnap gone", lambda: not c.running())
    time.sleep(2)
    c.eq("ffmpeg processes", c.ffmpeg_count(), 0)
    c.eq("video files", c.files(c.env.movies), [])
    c.be.input_close()
    c.shot("panel after quit")
    c.eyes("no screen sharing indicator")


@case("SYS-15")
def sys15(c):
    c.open()
    c.home()
    c.be.key("Control", "w")
    c.no_window()
    c.ok("app stays in the tray", c.running() and c.be.tray_item() is not None)
    c.open_overlay()
    c.ok("Super+Shift+C captures", c.overlay() is not None)
    c.be.key("Escape")


@case("SYS-16")
def sys16(c):
    c.keep_desktop()
    c.open()
    for dark in (False, True):
        c.be.set_dark(dark)
        time.sleep(1)
        open_home(c)
        c.shot("%s window" % ("dark" if dark else "light"))
        c.be.key("Control", "w")
        c.no_window()
        c.open_overlay()
        c.shot("%s overlay" % ("dark" if dark else "light"))
        c.ok("shortcut works (%s)" % ("dark" if dark else "light"), c.overlay() is not None)
        c.be.key("Escape")
        c.no_window()
    c.eyes("window follows light and dark; the overlay stays usable")


@case("SYS-17")
def sys17(c):
    c.open()
    open_home(c)
    c.be.key("Control", "q")
    time.sleep(2)
    c.ok("Ctrl+Q does nothing", c.running() and home_window(c) is not None,
         "running %s, home window open %s" % (c.running(), home_window(c) is not None))
