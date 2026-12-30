"""REC: screen recording."""
import os
import re
import time

import images
import ui
from backend import run
from common import settings_window
from framework import BLUE, H, SNAP_NAME, W, Stop, case

FX1, FY1, FX2, FY2 = ui.FRAME
DEFAULT = (FX2 - FX1, FY2 - FY1)  # 75 % of the screen
SMALL = (660, 420, 1260, 660)  # a 600 x 240 frame in the middle


def check_video(c, path, size=None, fps=15, seconds=None, audio=None):
    v = c.video(path)
    c.eq("codec", v["codec"], "h264")
    c.eq("fps", v["fps"], float(fps))
    c.eq("audio", v["audio"] or "none", audio or "none")
    if size:
        good = abs(v["w"] - size[0]) <= 1 and abs(v["h"] - size[1]) <= 1
        c.ok("video size", good, "%dx%d" % (v["w"], v["h"]) if good else "%dx%d (want %dx%d)" % ((v["w"], v["h"]) + size))
    if seconds:
        c.ok("duration", seconds[0] <= v["duration"] <= seconds[1], "%.1f s" % v["duration"])
    return v


def draw_frame(c, area):
    """Draw a new frame in the record overlay."""
    c.drop_frame()
    c.be.drag(*area)
    time.sleep(0.4)
    c.be.move(100, 900)
    time.sleep(0.4)


def clean_frame(c, path, before, area, label="video shows exactly the area"):
    """A frame from the middle of the video equals the screen before recording."""
    img = c.frame(path, 1.5)
    want = before.crop(area)
    if not img or abs(img.width - want.width) > 1 or abs(img.height - want.height) > 1:
        return c.ok(label, False, "frame %s, area %dx%d" % (img and "%dx%d" % img.size, want.width, want.height))
    size = (min(img.width, want.width), min(img.height, want.height))
    off = images.differing(img.crop((0, 0) + size), want.crop((0, 0) + size), tol=40)
    share = off / (size[0] * size[1])
    return c.ok(label, share < 0.004, "%.2f%% of pixels differ" % (100 * share))


def video_window(c, win):
    c.ok("video window", c.is_video_window(win), "%dx%d" % (win["w"], win["h"]))


@case("REC-01")
def rec01(c):
    c.open(scene=("--moving",))  # default settings: Capture mouse cursor is on
    spot, away = (300, 800), (1500, 300)  # plain colour inside the frame; away from it
    c.be.move(*away)
    before = c.screen()
    c.be.move(*spot)
    time.sleep(0.6)
    c.record_overlay()
    c.be.move(*away)
    time.sleep(0.6)
    c.settle()
    first = c.shot("record overlay")
    time.sleep(1)
    c.eq("frozen (pixels changed in 1 s)", images.differing(first, c.screen()), 0)
    inside = images.brightness(first, (300, 200, 600, 300))
    outside = images.brightness(first, (60, 200, 200, 300))
    was = images.brightness(before, (300, 200, 600, 300))
    c.ok("75% frame: inside clear, outside dimmed", abs(inside - was) < 4 and outside < was * 0.8,
         "inside %.0f, outside %.0f, before %.0f" % (inside, outside, was))
    pointer = (spot[0] - 8, spot[1] - 8, spot[0] + 30, spot[1] + 36)
    off = images.differing(before, first, pointer, tol=40)
    c.ok("no pointer in the frozen picture", off == 0, "%d pixels differ at the old spot" % off)
    c.eyes("8 handles, size pill, full screen button, Record button with '15 fps · High · No audio', "
           "hint 'Drag to move or resize, Enter: record, Esc: cancel'")
    c.be.key("Escape")


@case("REC-02")
def rec02(c):
    c.open({"autosave_movies": True}, scene=("--moving",))
    took = c.start_recording()
    if c.be.name == "kde":
        c.ok("starts at once", took < 2.5, "%.1f s" % took)
    else:
        c.ok("starts after the countdown", took >= 2.3, "%.1f s" % took)
    time.sleep(4)
    c.shot("while recording")
    time.sleep(6)
    win = c.stop_recording()
    video_window(c, win)
    c.shot("video window")
    names = c.files(c.env.movies)
    c.ok("file in the video folder", len(names) == 1 and re.fullmatch(SNAP_NAME + r"\.mp4", names[0]) is not None,
         ", ".join(names) or "none")
    path = c.recorded_file()
    check_video(c, path, DEFAULT, seconds=(9, 13))
    a, b = c.frame(path, 1, "frame1"), c.frame(path, 8, "frame8")
    c.ok("picture moves", images.differing(a, b) > 500)
    c.record_overlay()
    c.shot("size pill")
    c.be.key("Escape")
    c.eyes("size pill in the last picture reads %d x %d" % DEFAULT)


@case("REC-03")
def rec03(c):
    c.open(scene=("--moving",))
    c.start_recording()
    time.sleep(4)
    win = c.stop_recording()
    video_window(c, win)
    c.eq("no file yet", c.files(c.env.movies), [])
    c.shot("video window")
    c.be.click(*ui.at(c.be.name, win, *ui.TOP["video_save"]))
    path = c.wait_file(c.env.movies)
    check_video(c, path, DEFAULT)
    c.ok("file after Save", path.endswith(".mp4"), os.path.basename(path))


@case("REC-04")
def rec04(c):
    c.open()
    before = c.screen()
    c.record_overlay()
    draw_frame(c, (300, 300, 940, 660))
    c.be.drag(450, 370, 550, 410)  # move by 100, 40 (away from the panel in the middle)
    time.sleep(0.4)
    c.be.drag(1040, 700, 1140, 760)  # bottom right handle
    time.sleep(0.4)
    c.be.move(100, 900)
    c.settle()
    c.shot("moved and resized frame")
    want = (400, 340, 1140, 760)
    c.be.key("Return")
    c.wait_recording()
    time.sleep(4)
    win = c.stop_recording()
    path = c.recorded_file()
    check_video(c, path, (want[2] - want[0], want[3] - want[1]))
    clean_frame(c, path, before, want)
    c.eyes("the frame and the size pill (740 x 420) in the first picture")


@case("REC-05")
def rec05(c):
    c.open()
    c.record_overlay()
    before = images.brightness(c.screen(), (300, 200, 600, 300))
    c.drop_frame()
    c.be.move(400, 800)
    img = c.shot("after a tiny frame")
    now = images.brightness(img, (300, 200, 600, 300))
    c.ok("frame dropped", now < before * 0.85, "brightness %.0f -> %.0f" % (before, now))
    c.be.key("Return")
    c.wait_recording()
    time.sleep(4)
    c.stop_recording()
    check_video(c, c.recorded_file(), (W, H))
    c.eyes("hint 'Drag to choose the area to record'")


def handles_free(c, label, img, area):
    """All 8 round handles of the frame show: none of the dark glass lies over them. (A shadow
    may grey them a little.)"""
    x1, y1, x2, y2 = area
    middle = ((x1 + x2) // 2, (y1 + y2) // 2)
    hidden = [(x, y) for x in (x1, middle[0], x2) for y in (y1, middle[1], y2)
              if (x, y) != middle and not all(min(images.pixel(img, x + dx, y + dy)[:3]) >= 190
                                              for dx, dy in ((-2, 0), (2, 0), (0, -2), (0, 2)))]
    c.ok("%s: all 8 handles free" % label, not hidden, "covered at %s" % hidden if hidden else None)


def hint_at(img, top):
    """Whether the hint's dark pill is there, its upper edge at `top`."""
    return images.share(img, (44, 46, 53), (860, top + 8, 1060, top + 32), tol=18) > 0.6


@case("REC-06", timeout=300)
def rec06(c):
    c.open()
    # Name, area and whether the hint has to go to the top.
    areas = (("small", (800, 500, 900, 560), False),
             ("short", (660, 500, 1020, 625), False),
             ("very short", (660, 500, 1020, 570), False),
             ("tiny", (900, 500, 924, 524), False),
             ("near the bottom", (600, 900, 1300, 1070), True),
             ("short, near the bottom", (660, 940, 1020, 1040), True),
             ("tall and narrow", (300, 4, 500, H - 4), False))
    for name, area, top in areas:
        c.record_overlay()
        draw_frame(c, area)
        img = c.shot(name + " area")
        handles_free(c, name, img, area)
        if top:
            c.ok("%s: hint at the top" % name, hint_at(img, 10) and not hint_at(img, H - 50))
        else:
            c.ok("%s: hint at the bottom" % name, hint_at(img, H - 50) and not hint_at(img, 10))
        c.be.key("Escape")
        c.no_window()
    c.eyes("the panel, the size pill, the full screen button and the hint are fully on screen "
           "and do not lie over each other")


@case("REC-07")
def rec07(c):
    c.open()
    before = c.screen()
    far = (30, 200, 200, 400)
    c.record_overlay()
    c.be.click(*ui.RECORD["full"])
    c.until(lambda: images.differing(before, c.screen(), far) == 0, 0.8)
    img = c.shot("full screen")
    c.ok("full screen: nothing dimmed", images.differing(before, img, far) == 0)
    # The full screen button sits in the top right corner of the frame.
    c.be.click(W - 33, 33)
    c.until(lambda: images.brightness(c.screen(), far) < images.brightness(before, far) * 0.85, 0.8)
    img = c.shot("toggled back")
    c.ok("back: dimmed again", images.brightness(img, far) < images.brightness(before, far) * 0.85)
    c.be.click(*ui.RECORD["full"])
    c.until(lambda: images.differing(before, c.screen(), far) == 0, 0.8)
    c.be.key("Return")
    took = c.wait_recording()
    time.sleep(6)
    c.shot("after 6 s of recording")
    bars = [w for w in c.windows() if w["h"] >= 20]
    if c.be.name == "kde":
        bar = max(bars, key=lambda w: w["y"], default=None)
        frame = [w for w in c.windows() if w["w"] > 1000 or w["h"] > 700]
        c.ok("no frame", not frame, "%d frame windows" % len(frame))
        c.ok("bar collapsed at the bottom right", bar is not None and bar["w"] < 160 and bar["x"] > W / 2
             and bar["y"] > H / 2, bar and "%dx%d@%d,%d" % (bar["w"], bar["h"], bar["x"], bar["y"]))
    else:
        c.ok("countdown first", took >= 2.3, "%.1f s" % took)
        c.ok("only the tray icon", not c.windows(), "%d windows" % len(c.windows()))
    time.sleep(4)
    c.stop_recording()
    check_video(c, c.recorded_file(), (W, H), seconds=(9, 14))
    if c.be.name == "kde":
        c.eyes("collapsed pill in the third picture")
    else:
        c.eyes("tray icon in the third picture")


@case("REC-08")
def rec08(c):
    c.open()
    c.record_overlay()
    c.be.key("Escape")
    c.no_window(5)
    c.ok("Esc cancels, no window", not c.recording())
    c.record_overlay()
    c.be.click(*ui.RECORD["options"])
    c.be.move(100, 900)
    options = c.settle()
    c.shot("options")
    c.be.click(*ui.RECORD["quality"])
    c.be.move(100, 900)
    menu = c.settle()
    c.shot("options with a menu")
    c.ok("a menu opened", images.differing(options, menu) > 500)
    c.be.key("Escape")
    time.sleep(0.8)
    after = c.settle()
    off = images.differing(options, after, (850, 500, 1250, 780))
    c.ok("first Esc closes only the menu", c.overlay() is not None and off < 300, "%d pixels differ" % off)
    c.be.key("Escape")
    c.until(lambda: not c.windows(), 1)
    c.shot("after the second Esc")
    c.ok("second Esc cancels", not c.windows(), "%d windows" % len(c.windows()))


@case("REC-10")
def rec10(c):
    sizes, videos = {}, {}
    for quality in ("High", "Medium", "Low"):
        c.open({"quality": quality}, scene=("--moving",))
        c.start_recording()
        time.sleep(6)
        c.stop_recording()
        path = c.recorded_file()
        videos[quality] = c.video(path)
        sizes[quality] = os.path.getsize(path) / max(0.1, videos[quality]["duration"])
    c.ok("High > Medium (bytes per second)", sizes["High"] > sizes["Medium"],
         "%d > %d" % (sizes["High"], sizes["Medium"]))
    low = videos["Low"]
    c.ok("Low is half size", abs(low["w"] - DEFAULT[0] / 2) <= 2 and abs(low["h"] - DEFAULT[1] / 2) <= 2,
         "%dx%d" % (low["w"], low["h"]))


@case("REC-13", timeout=240)
def rec13(c):
    spot, away = (300, 800), (1500, 300)  # plain colour inside the frame; away from it
    pointer = (spot[0] - 8 - FX1, spot[1] - 8 - FY1, spot[0] + 30 - FX1, spot[1] + 36 - FY1)  # in the video
    c.open()  # default settings: Capture mouse cursor is on
    c.be.move(*away)
    clean = c.screen().crop(ui.FRAME)
    for n, on in enumerate((True, False, False), 1):
        if n == 2:
            c.stop_app()
            c.write_settings(dict(c.settings(), capture_cursor=False))
            c.launch()
        mark = c.log_size()
        c.start_recording()
        c.be.move(*spot)
        time.sleep(3)
        c.stop_recording()
        img = c.frame(c.recorded_file(), -0.5, "video%d" % n)
        off = images.differing(img, clean, pointer, tol=40)
        label = "recording %d, cursor %s" % (n, "on" if on else "off")
        c.ok(label + ": pointer in the video" if on else label + ": no pointer in the video",
             off > 50 if on else off == 0, "%d pixels differ at the pointer" % off)
        shares = [line for line in c.log_from(mark).splitlines() if "screen share for" in line]
        c.eq(label + ": shares started", len(shares), 2 if on else 1)
        c.ok(label + ": no share dialog", not any(line.endswith("asking") for line in shares))
    c.record_overlay()
    c.be.click(*ui.RECORD["options"])
    c.be.move(100, 900)
    c.settle()
    c.shot("recording options")
    c.be.key("Escape")
    c.eyes("'Capture mouse cursor' is off in the last picture; the script set it in settings.json, "
           "so try the switch itself and a restart by hand")


@case("REC-15")
def rec15(c):
    c.open()
    c.record_overlay()
    c.be.click(*ui.RECORD["options"])
    c.be.move(100, 900)
    c.settle()
    c.shot("recording options")
    c.be.key("Escape")
    c.eyes("no 'Capture mouse clicks' switch in the options")


def ring(img, area, gap=12):
    """The strips just outside an area."""
    x1, y1, x2, y2 = area
    return [img.crop(box) for box in ((x1 - gap, y1 - gap, x2 + gap, y1), (x1 - gap, y2, x2 + gap, y2 + gap),
                                      (x1 - gap, y1, x1, y2), (x2, y1, x2 + gap, y2))]


@case("REC-16")
def rec16(c):
    c.open()
    before = c.screen()
    c.record_overlay()
    draw_frame(c, SMALL)
    c.be.key("Return")
    c.wait_recording()
    time.sleep(4)
    img = c.shot("while recording")
    if c.be.name == "kde":
        red = sum(images.red(part) for part in ring(img, SMALL))
        c.ok("red frame outside the area", red > 2000, "%d red px" % red)
        bar = [w for w in c.windows() if w["w"] in range(200, 400) and w["h"] in range(30, 60)]
        c.ok("bar below the area", bool(bar) and bar[0]["y"] >= SMALL[3],
             bar and "%dx%d@%d,%d" % (bar[0]["w"], bar[0]["h"], bar[0]["x"], bar[0]["y"]))
        c.eyes("bar shows red dot, time, collapse, Stop, pause and Cancel")
    else:
        c.ok("no window: no frame, no bar", not c.windows(), "%d windows" % len(c.windows()))
        off = sum(images.differing(a, b) for a, b in zip(ring(before, SMALL), ring(img, SMALL)))
        c.ok("nothing drawn around the area", off == 0, "%d pixels differ" % off)
    win = c.stop_recording()
    path = c.recorded_file()
    check_video(c, path, (SMALL[2] - SMALL[0], SMALL[3] - SMALL[1]))
    clean_frame(c, path, before, SMALL, "nothing of DyoSnap in the video")


def bar_window(c):
    return next((w for w in c.windows() if w["w"] in range(200, 400) and w["h"] in range(30, 60)), None)


def bar_click(c, name):
    win = c.wait("the control bar", lambda: bar_window(c), 5)
    c.be.click(win["x"] + ui.BAR[name][0], win["y"] + ui.BAR[name][1])


def pause_resume(c, how, label):
    how()
    c.wait("paused (recorder stopped)", lambda: not c.recording(), 8)
    time.sleep(1.5)
    c.shot("paused " + label)
    time.sleep(3.5)
    c.ok("%s: paused for 5 s" % label, not c.recording())
    how()
    c.wait_recording()


@case("REC-18")
def rec18(c):
    c.open(scene=("--moving",))
    c.start_recording()
    start = time.time()
    time.sleep(3)
    pause_resume(c, lambda: c.be.tray_click("Pause"), "tray")
    time.sleep(3)
    if c.be.name == "kde":
        pause_resume(c, lambda: bar_click(c, "pause"), "bar")
        time.sleep(2)
    wall = time.time() - start
    c.stop_recording()
    path = c.recorded_file()
    pauses = 2 if c.be.name == "kde" else 1
    v = check_video(c, path)
    active = wall - 5 * pauses
    c.ok("video without the pause", active - 3.5 <= v["duration"] <= active + 1.5,
         "%.1f s of %.1f s" % (v["duration"], wall))
    c.eq("one video", len([n for n in c.files(c.env.runtime) if n.endswith(".mp4")]), 1)
    c.eyes("paused pictures: orange ring (KDE: orange frame and dot), time stands still")


@case("REC-20")
def rec20(c):
    c.open(scene=("--moving",))
    c.start_recording()
    time.sleep(3)
    win = c.stop_recording()
    video_window(c, win)
    time.sleep(4)
    c.ok("no second recording", not c.recording() and not c.overlay())
    c.shot("video window")


def nothing_left(c, label):
    c.wait("recorder gone", lambda: not c.recording(), 10)
    time.sleep(2)
    left = [n for n in c.files(c.env.runtime) if re.match(r"(rec|screencast)-.*\.mp4$", n)]
    c.ok("%s: no window" % label, not c.windows())
    c.eq("%s: files" % label, c.files(c.env.movies) + left, [])
    c.eq("%s: ffmpeg processes" % label, c.ffmpeg_count(), 0)


@case("REC-21")
def rec21(c):
    def cancel():
        if c.be.name == "kde":
            bar_click(c, "cancel")
        else:
            c.be.tray_click("Cancel")

    c.open(scene=("--moving",))
    c.start_recording()
    time.sleep(3)
    cancel()
    nothing_left(c, "cancel")
    c.start_recording()
    time.sleep(2)
    c.be.tray_click("Pause")
    c.wait("paused", lambda: not c.recording(), 8)
    time.sleep(1)
    c.be.tray_click("Pause")
    c.wait_recording()
    time.sleep(2)
    cancel()
    nothing_left(c, "after a pause")


@case("REC-26")
def rec26(c):
    c.open()
    clean = c.screen()
    c.capture()
    c.be.key("Control", ",")
    c.until(lambda: settings_window(c), 1.5)
    c.settle()
    c.shot("editor and settings open")
    c.record_overlay()
    c.be.key("Return")
    c.wait_recording()
    time.sleep(3)
    wins = [w for w in c.windows() if w["w"] > 400 and w["h"] > 300]
    c.ok("windows closed while recording", not wins, "%d windows" % len(wins))
    win = c.stop_recording()
    video_window(c, win)
    c.eq("windows after stop", len(c.windows()), 1)
    path = c.recorded_file()
    first = c.frame(path, 0, "first")
    want = clean.crop(ui.FRAME)
    off = images.differing(first.crop((0, 0) + want.size), want, tol=40)
    c.ok("first frame without DyoSnap", off < 0.004 * want.width * want.height, "%d pixels differ" % off)


@case("REC-27")
def rec27(c):
    c.open({"autosave_movies": True}, scene=("--moving",))
    c.watch_notifications()
    os.chmod(c.env.movies, 0o500)
    try:
        c.start_recording()
        time.sleep(3)
        c.be.key("Super", "Shift", "v")
        c.wait("recorder gone", lambda: not c.recording(), 20)
        time.sleep(2)
        c.shot("after stop, read only video folder")
        c.eq("no empty file", c.files(c.env.movies), [])
    finally:
        os.chmod(c.env.movies, 0o755)
    c.eyes("toast 'Could not save the video' with the reason")


@case("REC-28")
def rec28(c):
    c.open(scene=("--moving",))
    c.start_recording()
    time.sleep(3)
    run(["pkill", "-f", "^[^ ]*ffmpeg .*/dyosnap/frames-"])
    c.wait("a window", c.app_window, 15)
    c.settle()
    c.shot("after ffmpeg was killed")
    c.ok("recording ended", not c.recording())
    entries = [e[1] for e in c.be.tray_menu()[2]]
    c.ok("tray menu is the idle one", "Cancel Recording" not in entries)
    c.eyes("message starting with 'Recording stopped', camera icon is back")
