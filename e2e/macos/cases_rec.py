"""REC: screen recording. The default frame is 1440 x 900 points (75 % of the screen); a video
has two pixels per point."""
import re
import time

import common
import images
import ui
from framework import BACK, H, MOVIES, RUNTIME, SNAP_NAME, TRIES, W, Stop, case

FRAME_SIZE = (1440, 900)
VIDEO_SIZE = (2 * FRAME_SIZE[0], 2 * FRAME_SIZE[1])
# A moving area: the counter and the square of the backdrop.
MOVE_AREA = (1060, 420, 1760, 760)
# The hint's dark pill over the dimmed picture.
HINT_GLASS = (44, 46, 53)


def park(c):
    """Pointer onto the menu bar, out of the way. The magnifier below it shows its picture
    undimmed: `lit` only counts rows that are wider than it."""
    c.move(1000, 8)
    time.sleep(1.5)


def lit(c, img=None):
    """Bounding box of the part of the record overlay that is not dimmed."""
    if img is None:
        park(c)
        img = c.screen()
    box = undimmed(img, (0, 30, W, H), least=120)
    if not box:
        raise Stop("no undimmed area on the record overlay")
    return box


def undimmed(img, rect, least=16):
    """Box of the rows and columns with many points of the backdrop's plain colour; single
    points of that colour (in the Dock, say) do not count."""
    x0, y0, x1, y1 = rect
    rows, columns = [], [0] * img.width
    for y, row in img.rows(rect):
        hits = [x for x in range(x1 - x0)
                if abs(row[3 * x] - BACK[0]) <= 3 and abs(row[3 * x + 1] - BACK[1]) <= 3
                and abs(row[3 * x + 2] - BACK[2]) <= 3]
        if len(hits) >= least:
            rows.append(y)
            for x in hits:
                columns[x0 + x] += 1
    xs = [x for x, n in enumerate(columns) if n >= least]
    return (xs[0], rows[0], xs[-1] + 1, rows[-1] + 1) if rows and xs else None


def near_box(c, label, box, want, tol=4):
    good = all(abs(box[i] - want[i]) <= tol for i in range(4))
    return c.ok(label, good, "%d,%d-%d,%d" % box if good else "%d,%d-%d,%d (want %d,%d-%d,%d)" % (box + want))


def record_button(c, img=None):
    """Centre of the red Record button, or None."""
    img = img or c.screen()
    n, box = images.find(img, images.is_red, (0, 0, W, H))
    if n < 500:
        return None
    # The backdrop has a red patch of its own: look for the button's narrow height.
    for top in range(0, H - 30, 8):
        m, part = images.find(img, lambda r, g, b: r > 190 and g < 60 and b < 60, (0, top, W, top + 30))
        if m > 800 and part[2] - part[0] < 130:
            return ((part[0] + part[2]) // 2, (part[1] + part[3]) // 2)
    return None


def draw_frame(c, area):
    """Replace the default frame: a tiny frame outside it is dropped, then drag the new one."""
    for attempt in range(1, TRIES + 1):
        frame_drag(c, 60, 60, 68, 66)
        frame_drag(c, *area)
        last = last_frame(c)
        want = [min(v, limit) for v, limit in zip(area, (W, H, W, H))]  # the app stops at the edges
        if last and all(abs(a - b) <= 6 for a, b in zip(last, want)):
            return
        c.env.log("  note: the new frame is %s, drawn again" % (last,))
    raise Stop("the new frame is not drawn")


def last_frame(c):
    """The frame as the app logged it at the end of the last drag, in points."""
    found = re.findall(r"drag stopped.*area Some\(\[\[([\d.]+) ([\d.]+)\] - \[([\d.]+) ([\d.]+)\]\]\)", c.app_log())
    return tuple(int(float(v)) for v in found[-1]) if found else None


def record_button_pos(c):
    """The panel sits in the middle of the frame, or below or above a small one."""
    park(c)
    return c.wait("Record button on the overlay", lambda: record_button(c), 15)


def frame_drag(c, x1, y1, x2, y2):
    """Drag on the record overlay. The VM often loses the first one after the overlay opened:
    a drag that the app did not log at all is repeated. What the drag did to the frame is for
    the case to check."""
    seen = c.log_count("drag stopped")
    for attempt in range(1, TRIES + 1):
        c.input("move", x1, y1, "wait", 2)
        c.drag(x1, y1, x2, y2)
        end = time.time() + 10
        while time.time() < end:
            if c.log_count("drag stopped") > seen:
                c.pause(3)
                return
            time.sleep(0.5)
        c.env.log("  note: drag %d did nothing" % attempt)
    raise Stop("the record overlay takes no drag")


def close_overlay(c):
    """Esc on the overlay, a second time if the VM lost the first one."""
    for attempt in (1, 2):
        c.key("escape")
        try:
            c.wait("overlay closed", lambda: not c.overlay(), 15)
            return
        except Stop:
            c.env.log("  note: Esc %d did not close the overlay" % attempt)
    raise Stop("Esc does not close the overlay")


def record(c, seconds=4, area=None, quick=False):
    """Open the overlay (unless open), choose the area, record for `seconds`, stop.
    `quick`: return as soon as the video window is there (see wait_window)."""
    if not c.overlay():
        c.open_record_overlay()
    if area:
        draw_frame(c, area)
        c.click_record(record_button_pos(c))
    else:
        c.click_record()
    time.sleep(seconds)
    return c.stop_recording(quick)


def open_options(c):
    """The record overlay with the recording options open. A click right after the overlay
    appeared is lost, so the pointer moves first."""
    c.open_record_overlay()
    c.input("move", 1040, 620, "wait", 2, "click", *ui.RECORD["options"])
    time.sleep(3)


def choose(c, x, y):
    """Click in the options: the app renders slowly here and must see the pointer first."""
    c.input("move", x, y, "wait", 2, "click", x, y)
    time.sleep(2)


def choose_item(c, x, y):
    """Choose an entry of an open value menu. The entry under the pointer is blue while the
    menu is open; a click that did nothing is repeated."""
    blue = lambda r, g, b: b > 190 and r < 110
    for attempt in (1, 2, 3):
        choose(c, x, y)
        if images.find(c.screen(), blue, (x - 40, y - 12, x + 40, y + 12))[0] < 100:
            return
        c.env.log("  note: click %d on the menu entry did nothing" % attempt)
    raise Stop("the menu entry does not take a click")


def options_picture(c):
    c.move(100, 900)
    time.sleep(1)
    return c.settle((800, 560, 1140, 830))


def sized(c, info, size, label="video size"):
    got = (info["w"], info["h"])
    good = all(abs(got[i] - size[i]) <= 3 for i in (0, 1))
    return c.ok(label, good, "%dx%d" % got if good else "%dx%d (want %dx%d)" % (got + size))


def movie_files(c):
    return [n for n in c.files(MOVIES) if n.rsplit(".", 1)[-1] in ("mp4", "mov", "gif")]


@case("REC-01")
def rec01(c):
    c.open()  # default settings: Capture mouse cursor is on
    spot = (340, 300)  # on the red patch, inside the frame
    park(c)
    before = c.screen()
    c.move(*spot)
    time.sleep(1)
    c.open_record_overlay()
    park(c)
    time.sleep(2)
    img = c.shot("record overlay")
    off = images.differing(before, img, (spot[0] - 8, spot[1] - 8, spot[0] + 30, spot[1] + 36), tol=40)
    c.ok("no pointer in the frozen picture", off == 0, "%d pixels differ at the old spot" % off)
    near_box(c, "frame of 75 %", lit(c, img), ui.FRAME)
    pos = record_button(c, img)
    c.ok("red Record button", bool(pos) and abs(pos[1] - ui.RECORD["record"][1]) <= 20,
         "at %d,%d" % pos if pos else "none")
    c.key("escape")
    c.eyes("8 round handles, size pill at the top right, full screen button, summary like "
           "'15 fps · High · No audio', hint 'Drag to move or resize, ..., Enter: record, Esc: cancel'")


@case("REC-02")
def rec02(c):
    c.open({"autosave_movies": True})
    c.open_record_overlay()
    time.sleep(2)
    c.shot("overlay with the size pill")
    started = c.click_record()
    c.ok("recording starts at once", started < 10, "running after %.0f s" % started)
    begin = time.time()
    c.moving()
    time.sleep(10)
    wall = time.time() - begin + 1
    c.stop_recording()
    c.ok("video window", c.is_video_window(c.app_window()))
    c.shot("video window")
    path = c.wait_file(MOVIES, SNAP_NAME + r"\.mp4", 30)
    c.note(path.rsplit("/", 1)[-1])
    info = c.video(path)
    c.eq("codec", info["codec"], "h264")
    c.eq("fps", info["fps"], 15.0)
    c.ok("length about 10 s", 9 <= info["duration"] <= wall + 2, "%.1f s" % info["duration"])
    c.ok("no audio stream", info["audio"] is None, info["audio"])
    sized(c, info, VIDEO_SIZE)
    c.eyes("the size pill reads 2880 × 1800")


@case("REC-03")
def rec03(c):
    c.open()
    record(c, 3)
    c.ok("video window", c.is_video_window(c.app_window()))
    time.sleep(3)
    c.eq("new files in Movies", movie_files(c), [])


@case("REC-04", timeout=300)
def rec04(c):
    c.open()
    c.open_record_overlay()
    frame_drag(c, 1500, 900, 1400, 850)  # inside the frame: move it
    park(c)
    c.shot("frame moved")
    near_box(c, "moved by its middle", lit(c), (140, 100, 1580, 1000))
    frame_drag(c, 1580, 1000, 1180, 800)  # bottom right handle
    near_box(c, "resized by the corner", lit(c), (140, 100, 1180, 800))
    frame_drag(c, 1180, 450, 1000, 450)  # right side handle
    near_box(c, "resized by the side", lit(c), (140, 100, 1000, 800))
    frame_drag(c, 1000, 800, 60, 60)  # the corner past the opposite one: a minimum size stays
    park(c)
    c.shot("smallest frame")
    # The handles cover a frame this small: its size comes from the app's log.
    last = last_frame(c)
    size = (last[2] - last[0], last[3] - last[1]) if last else (0, 0)
    c.ok("stops at a small minimum", all(16 <= v <= 40 for v in size), "%dx%d points (app log)" % size)
    close_overlay(c)
    c.open_record_overlay()
    frame_drag(c, 1400, 900, 1600, 1000)  # make room: move the frame away from the top left
    close_overlay(c)
    area = (1000, 180, 1480, 560)
    before = c.screen()
    c.open_record_overlay()
    draw_frame(c, area)
    park(c)
    img = c.shot("new frame drawn outside")
    near_box(c, "new frame", undimmed(img, (900, 100, 1600, 640)) or (0, 0, 0, 0), area)
    c.click_record(record_button_pos(c))
    time.sleep(3)
    c.stop_recording()
    path = c.recorded_file()
    sized(c, c.video(path), (960, 760))
    frame = c.frame(c.fetch_video(path), 1.0)
    part = before.crop(area)
    small = images.Image(part.width, part.height, b"".join(
        bytes(v for x in range(part.width) for v in frame.pixel(min(2 * x, frame.width - 1),
                                                                min(2 * y, frame.height - 1)))
        for y in range(part.height)))
    off = images.differing(small, part, tol=45)
    c.ok("video shows the area", off < 0.02 * part.width * part.height, "%d points differ" % off)
    c.eyes("cursor shows move or resize over the frame; the size pill follows")


@case("REC-05")
def rec05(c):
    c.open()
    c.open_record_overlay()
    c.drag(60, 60, 68, 66)
    c.pause(3)
    park(c)
    img = c.shot("tiny frame dropped")
    c.ok("frame dropped", not record_button(c, img) and not images.near(img.pixel(64, 63), BACK, 3))
    c.key("return")
    c.wait_recording()
    time.sleep(3)
    c.stop_recording()
    sized(c, c.video(c.recorded_file()), (2 * W, 2 * H), "Enter records the whole screen")
    c.eyes("hint 'Drag to choose the area to record'")


def handles_free(c, label, img):
    """All 8 round handles of the frame show: none of the dark glass lies over them. (A shadow
    may grey them a little.)"""
    x1, y1, x2, y2 = last_frame(c)
    middle = ((x1 + x2) // 2, (y1 + y2) // 2)
    hidden = [(x, y) for x in (x1, middle[0], x2) for y in (y1, middle[1], y2)
              if (x, y) != middle and not all(min(img.pixel(x + dx, y + dy)) >= 190
                                              for dx, dy in ((-2, 0), (2, 0), (0, -2), (0, 2)))]
    c.ok("%s: all 8 handles free" % label, not hidden, "covered at %s" % hidden if hidden else None)


def hint_at(img, top):
    """Whether the hint's dark pill is there, its upper edge at `top`."""
    return images.share(img, HINT_GLASS, (790, top + 8, 990, top + 32), tol=18) > 0.6


@case("REC-06", timeout=900)
def rec06(c):
    c.open()
    # Name, area and whether the hint has to go to the top.
    areas = (("small", (900, 500, 1020, 580), False),
             ("short", (700, 500, 1060, 625), False),
             ("very short", (700, 500, 1060, 570), False),
             ("tiny", (900, 500, 924, 524), False),
             ("near the bottom", (500, 1060, 800, 1170), True),
             ("near the bottom, under the hint", (760, 1000, 1160, 1170), True),
             ("tall and narrow", (1300, 40, 1500, 1180), False))
    for name, area, top in areas:
        c.open_record_overlay()
        draw_frame(c, area)
        x, y = record_button_pos(c)
        img = c.shot(name + " area")
        c.ok("%s: panel on screen" % name, 0 < x < W and 0 < y < H, "button at %d,%d" % (x, y))
        handles_free(c, name, img)
        if top:
            c.ok("%s: hint at the top, below the menu bar" % name, hint_at(img, 48) and not hint_at(img, H - 50))
        else:
            c.ok("%s: hint at the bottom" % name, hint_at(img, H - 50) and not hint_at(img, 48))
        close_overlay(c)
    c.eyes("the panel, the size pill, the full screen button and the hint are fully on screen "
           "and do not lie over each other")


@case("REC-07", timeout=300)
def rec07(c):
    c.open()
    c.open_record_overlay()
    c.click(*ui.RECORD["full"])
    c.pause(3)
    img = c.shot("full screen frame")
    box = lit(c, img)
    c.ok("frame covers the screen", box[0] <= 4 and box[2] >= W - 4, "%d,%d-%d,%d" % box)
    c.click(*ui.RECORD["full_back"])
    c.pause(3)
    near_box(c, "back to the chosen area", lit(c), ui.FRAME)
    c.click(*ui.RECORD["full"])
    c.pause(3)
    c.key("return")
    c.wait_recording()
    time.sleep(5)
    c.shot("recording the whole screen")
    c.ok("no red frame", not c.frame_windows(), "%d frame windows" % len(c.frame_windows()))
    bar = c.bar()
    c.ok("pill at the bottom right above the Dock", bar["x"] + bar["w"] > W - 80 and 0.8 * H < bar["y"]
         and bar["y"] + bar["h"] < H - 60, "%d,%d %dx%d" % (bar["x"], bar["y"], bar["w"], bar["h"]))
    c.stop_recording()
    sized(c, c.video(c.recorded_file()), (2 * W, 2 * H))


@case("REC-08")
def rec08(c):
    panel = (800, 560, 1140, 830)
    c.open()
    c.open_record_overlay()
    c.key("escape")
    c.wait("overlay closed", lambda: not c.overlay(), 15)
    time.sleep(2)
    c.ok("Esc: no window", not c.app_windows() and not c.recording())
    c.eq("files in Movies", movie_files(c), [])
    open_options(c)
    options = options_picture(c)
    c.shot("options")
    c.click(*ui.OPTIONS["rate"])
    time.sleep(2)
    menu = options_picture(c)
    c.shot("options with a menu")
    opened = images.differing(options, menu, panel)
    c.ok("a value menu opened", opened > 2000, "%d points changed" % opened)
    c.key("escape")
    time.sleep(2)
    off = images.differing(options, options_picture(c), panel)
    c.ok("first Esc closes only the menu", c.overlay() is not None and off < 300, "%d points differ" % off)
    c.key("escape")
    c.wait("overlay closed by the second Esc", lambda: not c.overlay(), 15)
    time.sleep(2)
    c.ok("second Esc: no window, no recording", not c.app_windows() and not c.recording())
    c.eq("files in Movies afterwards", movie_files(c), [])


def set_rate(c, fps):
    """Choose a frame rate in the open options. The VM loses a click there now and then: the
    settings file tells whether the choice arrived."""
    for attempt in range(1, TRIES + 1):
        choose(c, *ui.OPTIONS["rate"])
        choose_item(c, *ui.OPTIONS["rate%d" % fps])
        if c.settings().get("fps") == fps:
            return
        c.env.log("  note: attempt %d did not set %d frames per second" % (attempt, fps))


@case("REC-09", timeout=420)
def rec09(c):
    for fps in (10, 60):
        c.open()
        c.moving()
        open_options(c)
        set_rate(c, fps)
        c.click_record()
        time.sleep(4)
        c.stop_recording()
        c.eq("video frames per second", c.video(c.recorded_file())["fps"], float(fps))
        c.eq("setting %d" % fps, c.settings().get("fps"), fps)
    c.restart()
    open_options(c)
    c.shot("options after a restart")
    c.key("escape")
    c.wait("overlay closed", lambda: not c.overlay(), 15)
    common.tray(c, "settings")
    win = c.wait("Settings window", c.settings_window, 15)
    time.sleep(2)
    choose(c, win["x"] + ui.SETTINGS_VIDEO[0], win["y"] + ui.SETTINGS_VIDEO[1])
    c.shot("Settings > Video after a restart")
    c.eyes("after the restart the panel and Settings > Video read 60 frames per second")


@case("REC-10", timeout=420)
def rec10(c):
    sizes, dims = {}, {}
    for quality in ("High", "Medium", "Low"):
        c.open({"quality": quality})
        c.moving()
        record(c, 6)
        path = c.recorded_file()
        info = c.video(path)
        dims[quality] = (info["w"], info["h"])
        sizes[quality] = int(c.vm.sh('stat -f %%z "%s"' % path)) / max(info["duration"], 1)
    c.ok("High is the largest, Medium smaller", sizes["High"] > sizes["Medium"],
         "%d / %d / %d bytes per second" % (sizes["High"], sizes["Medium"], sizes["Low"]))
    half = (dims["High"][0] // 2, dims["High"][1] // 2)
    c.eq("Low has half the size", "%dx%d" % dims["Low"], "%dx%d" % half)


@case("REC-13", timeout=420)
def rec13(c):
    spot = (900, 820)  # plain backdrop
    seen = {}
    for on in (True, False):
        c.open({"capture_cursor": on, "capture_clicks": False})
        c.open_record_overlay()
        c.click_record()
        c.move(*spot)
        time.sleep(4)
        c.stop_recording()
        frame = c.frame(c.fetch_video(c.recorded_file()), 2.5, "cursor-%s" % ("on" if on else "off"))
        x, y = 2 * (spot[0] - ui.FRAME[0]), 2 * (spot[1] - ui.FRAME[1])  # the video is the frame only
        part = (x - 8, y - 8, x + 30, y + 40)
        seen[on] = images.find(frame, lambda r, g, b: r + g + b < 300, part)[0]
    c.ok("pointer in the video with the switch on", seen[True] > 40, "%d dark pixels" % seen[True])
    c.ok("no pointer with it off", seen[False] == 0, "%d dark pixels" % seen[False])
    open_options(c)  # the switch is off: click it, then start again
    for attempt in range(1, TRIES + 1):  # a lost click leaves the settings as they are
        choose(c, *ui.OPTIONS["cursor"])
        if c.settings().get("capture_cursor"):
            break
        c.env.log("  note: click %d on the switch did nothing" % attempt)
    clicked = c.settings().get("capture_cursor") is True
    close_overlay(c)
    if not clicked:
        c.fails.append("input lost: none of %d clicks on the switch 'Capture mouse cursor' arrived" % TRIES)
        return
    c.ok("switch clicked on", clicked)
    c.restart()
    c.eq("kept after a restart", c.settings().get("capture_cursor"), True)
    open_options(c)
    c.shot("options after a restart")
    c.key("escape")
    c.eyes("after the restart the switch 'Capture mouse cursor' shows on")


@case("REC-16")
def rec16(c):
    area = (300, 580, 700, 760)  # inside the sand patch: no red of the backdrop
    c.open()
    c.open_record_overlay()
    draw_frame(c, area)
    c.click(*record_button_pos(c))
    c.wait_recording()
    time.sleep(3)
    img = c.shot("recording")
    ring = images.red(img, (area[0] - 6, area[1] - 6, area[2] + 6, area[1] + 1))
    inside = images.red(img, area)
    c.ok("thin red frame just outside the area", ring > 300 and inside == 0, "%d red points above, %d inside"
         % (ring, inside))
    bar = c.bar()
    c.ok("pill below the area", bar["y"] >= area[3] and abs(bar["x"] + bar["w"] // 2 - 500) <= 4,
         "%d,%d %dx%d" % (bar["x"], bar["y"], bar["w"], bar["h"]))
    for name in ("pause", "stop", "cancel"):
        dx, dy = ui.BAR[name]
        c.move(bar["x"] + dx, bar["y"] + dy)
        time.sleep(2.5)
        c.shot("tooltip " + name)
    c.stop_recording()
    path = c.recorded_file()
    sized(c, c.video(path), (800, 360))
    frame = c.frame(c.fetch_video(path), 1.0)
    share = images.share(frame, (232, 217, 176), tol=14)
    c.ok("neither frame nor pill in the video", images.red(frame) == 0 and share > 0.99,
         "%.1f%% sand" % (100 * share))
    c.eyes("pill: red dot, time, Pause, Stop, X; tooltips Pause recording, Stop recording, Cancel recording")


def amber(r, g, b):
    return r > 200 and 120 < g < 200 and b < 90


@case("REC-18", timeout=300)
def rec18(c):
    c.open()
    c.open_record_overlay()
    c.click_record()
    begin = time.time()
    c.moving()
    time.sleep(5)
    c.bar_click("pause")
    first = time.time() - begin
    c.wait("recorder paused", lambda: not c.recording(), 15)
    c.move(20, 620)
    time.sleep(3)
    bar = c.bar()
    rect = (bar["x"], bar["y"], bar["x"] + bar["w"], bar["y"] + bar["h"])
    one = c.shot("paused")
    time.sleep(5)
    two = c.screen()
    c.eq("time stands still (points of the pill changed in 5 s)", images.differing(one, two, rect), 0)
    c.ok("amber dot and frame", images.find(one, amber, rect)[0] > 10
         and images.find(one, amber, (ui.FRAME[0] - 6, ui.FRAME[1] - 6, ui.FRAME[2] + 6, ui.FRAME[1] + 1))[0] > 500)
    c.bar_click("pause")
    c.wait("recorder resumed", c.recording, 20)
    resumed = time.time()
    time.sleep(5)
    c.move(20, 620)
    c.shot("before stop")
    second = time.time() - resumed
    c.stop_recording()
    info = c.video(c.recorded_file())
    total = first + second
    c.ok("video holds both parts without the pause", abs(info["duration"] - total) <= 3,
         "%.1f s for %.1f s of recording" % (info["duration"], total))
    c.eyes("the video length matches the time on the pill before stop (within 1 s); it plays both parts")


REC_KEYS = {"rec_pause": {"cmd": False, "alt": True, "ctrl": True, "shift": False, "code": "KeyP"},
            "rec_stop": {"cmd": False, "alt": True, "ctrl": True, "shift": False, "code": "KeyS"}}


@case("REC-19")
def rec19(c):
    c.open({"keys": REC_KEYS})
    c.open_record_overlay()
    c.click_record()
    c.vm.sh('open -F -a TextEdit "$G/files/x.png"; true')
    c.cleanup(lambda: c.vm.sh("pkill -x TextEdit; true"))
    time.sleep(4)
    c.key("ctrl+alt+p")
    c.wait("recorder paused", lambda: not c.recording(), 15)
    c.ok("pause key pauses", c.bar() is not None)
    c.key("ctrl+alt+p")
    c.wait("recorder resumed", c.recording, 20)
    c.ok("pause key resumes", True)
    bar = c.bar()
    c.move(bar["x"] + ui.BAR["stop"][0], bar["y"] + ui.BAR["stop"][1])
    time.sleep(2.5)
    c.shot("tooltip with the key")
    c.key("ctrl+alt+s")
    c.after_recording()
    c.ok("stop key ends and opens the video window", c.is_video_window(c.app_window()))
    c.eyes("the pill's tooltips show the keys")


@case("REC-20")
def rec20(c):
    c.open()
    c.start_recording()
    time.sleep(3)
    c.key("cmd+3")
    c.after_recording()
    c.ok("video window", c.is_video_window(c.app_window()))
    time.sleep(3)
    c.ok("no second recording", not c.recording() and c.bar() is None and c.overlay() is None
         and c.ffmpeg_count() == 0, "%d ffmpeg" % c.ffmpeg_count())


@case("REC-21", timeout=300)
def rec21(c):
    for paused in (False, True):
        label = "after pause and resume" if paused else "plain"
        c.open()
        c.start_recording()
        time.sleep(3)
        if paused:
            c.bar_click("pause")
            c.wait("recorder paused", lambda: not c.recording(), 15)
            c.bar_click("pause")
            c.wait("recorder resumed", c.recording, 20)
            time.sleep(2)
        c.bar_click("cancel")
        c.wait("pill and frame gone", lambda: not c.bar() and not c.frame_windows(), 20)
        time.sleep(5)
        c.ok("%s: no video window, no overlay" % label, not c.app_windows() and not c.overlay())
        c.eq("%s: files in Movies" % label, movie_files(c), [])
        c.eq("%s: ffmpeg processes" % label, c.ffmpeg_count(), 0)
        c.eq("%s: videos left in the temporary folder" % label,
             [n for n in c.files(RUNTIME) if n.endswith((".mp4", ".mov"))], [])


def usable(c):
    """The screen without the menu bar and the Dock, as x1, y1, x2, y2 in points."""
    out = c.vm.sh("""osascript -l JavaScript -e 'ObjC.import("AppKit"); const s = $.NSScreen.mainScreen, """
                  """f = s.frame, v = s.visibleFrame; [v.origin.x, f.size.height - v.origin.y - v.size.height, """
                  """v.origin.x + v.size.width, f.size.height - v.origin.y].map(Math.round).join(" ")'""")
    return tuple(int(v) for v in out.split())


def box(w):
    return (w["x"], w["y"], w["x"] + w["w"], w["y"] + w["h"])


@case("REC-22", timeout=600)
def rec22(c):
    c.open()
    c.start_recording()
    free = usable(c)
    c.ok("menu bar and Dock take room", free[1] > 0 and free[3] < H, "%d,%d-%d,%d" % free)
    timer = ui.BAR["timer"]

    def drag_bar(tx, ty, grab=timer):
        """Drag the pill, taken at `grab`, to a screen point. The pointer moves a little and
        waits first, so that the slow app has seen the drag start."""
        bar = c.bar()
        x, y = bar["x"] + grab[0], bar["y"] + grab[1]
        c.input("press", x, y, "to", x + (12 if tx > x else -12), y, "wait", 2, "to", tx, ty, "wait", 1.5,
                "release", tx, ty)
        time.sleep(3)
        return bar, c.bar()

    old, new = drag_bar(500, 800)
    want = (500 - timer[0], 800 - timer[1])
    c.ok("moves with the pointer", abs(new["x"] - want[0]) <= 4 and abs(new["y"] - want[1]) <= 4,
         "%d,%d -> %d,%d" % (old["x"], old["y"], new["x"], new["y"]))
    # Each pointer target is beyond where the pill may go, and the pill is taken where it would
    # hang out the most. `sides`: the sides of `free` it then lies against.
    for name, tx, ty, grab, sides in (
            ("top left", 2, 8, (44, 40), (0, 1)), ("bottom right", W - 2, H - 2, (18, 8), (2, 3)),
            ("bottom", W // 2, H - 2, (44, 4), (3,)), ("menu bar", W // 2, 8, (44, 40), (1,)),
            ("left", 1, 600, timer, (0,)), ("right", W - 2, 600, (18, 22), (2,))):
        _, bar = drag_bar(tx, ty, grab)
        got = box(bar)
        inside = got[0] >= free[0] and got[1] >= free[1] and got[2] <= free[2] and got[3] <= free[3]
        against = all(abs(got[i] - free[i]) <= 8 for i in sides)
        c.ok("%s: whole pill on screen, clear of menu bar and Dock, at the edge" % name, inside and against,
             "%d,%d-%d,%d" % got)
        if name == "bottom":
            c.shot("at the Dock")
    before = box(c.bar())
    c.move(900, 500)
    time.sleep(2)
    c.eq("stays where it was released", box(c.bar()), before)
    old, new = drag_bar(800, 600, ui.BAR["pause"])
    c.ok("a press on a button never drags", (old["x"], old["y"]) == (new["x"], new["y"]))
    c.bar_click("cancel")
    c.wait("buttons work after the move", lambda: not c.bar(), 20)
    c.ok("its X cancels", not c.recording())


@case("REC-23", timeout=600)
def rec23(c):
    c.open()
    areas = (("to the bottom", (500, 700, 900, H + 40)), ("nearly the whole height", (500, 32, 900, H + 40)),
             ("touching the left edge", (0, 400, 500, 800)))
    n = 0
    for name, area in areas:
        c.open_record_overlay()
        draw_frame(c, area)
        c.click_record(record_button_pos(c))
        time.sleep(4)
        bar = c.bar()
        c.shot(name)
        clamped = (area[0], area[1], area[2], min(area[3], H))
        centre = max((clamped[0] + clamped[2]) // 2, bar["w"] // 2)
        inside = 0 <= bar["x"] and bar["x"] + bar["w"] <= W and 0 <= bar["y"] and bar["y"] + bar["h"] <= H
        c.ok("%s: pill on screen, centred on the area" % name,
             inside and abs(bar["x"] + bar["w"] // 2 - centre) <= 6, "%d,%d" % (bar["x"], bar["y"]))
        c.stop_recording()
        n += 1
        local = c.fetch_video(c.recorded_file())
        for at, which in ((0.0, "first"), (-0.5, "last")):
            frame = c.frame(local, at, "%d-%s-frame" % (n, which))
            w, h = frame.size
            red = sum(images.red(frame, r) for r in
                      ((0, 0, w, 10), (0, h - 10, w, h), (0, 0, 10, h), (w - 10, 0, w, h)))
            c.ok("%s: no red line in the %s frame" % (name, which), red == 0, "%d red pixels" % red)
        c.key("cmd+w")
        c.no_window()
    c.eyes("frame sides outside the area show also over the Dock and menu bar; a side without room is not drawn")


@case("REC-26", timeout=300)
def rec26(c):
    c.open()
    c.capture()
    c.key("cmd+,")
    c.wait("Settings window", c.settings_window, 15)
    time.sleep(2)
    c.eq("windows open before", len(c.app_windows()), 2)
    c.open_record_overlay()
    c.ok("both closed before the screen froze", not c.app_windows())
    c.shot("record overlay")
    c.click_record()
    time.sleep(3)
    c.stop_recording()
    wins = c.app_windows()
    c.ok("only the video window opens", len(wins) == 1 and c.is_video_window(wins[0]), "%d windows" % len(wins))
    frame = c.frame(c.fetch_video(c.recorded_file()), 1.0)
    dark = images.find(frame, lambda r, g, b: images.near((r, g, b), (27, 28, 32), 8))[0]
    c.ok("not in the video", dark < 0.005 * frame.width * frame.height, "%d window pixels" % dark)


@case("REC-27", timeout=300)
def rec27(c):
    c.open({"autosave_movies": True})
    c.vm.sh('chmod 500 "%s"' % MOVIES)
    c.cleanup(lambda: c.vm.sh('chmod 755 "%s"' % MOVIES))
    record(c, 4, quick=True)
    c.shot("Movies not writable")  # first: the toast goes after 4 s
    c.ok("video window opens", c.is_video_window(c.app_window()))
    c.eq("files in Movies", movie_files(c), [])
    c.vm.sh('chmod 755 "%s"' % MOVIES)
    video = ui.Video(c, c.app_window())
    video.click("save")
    path = c.wait_file(MOVIES, SNAP_NAME + r"\.mp4", 30)
    c.ok("Save works after restore", c.video(path)["codec"] == "h264", path.rsplit("/", 1)[-1])
    c.eyes("toast 'Could not save the video' with the reason")


@case("REC-28")
def rec28(c):
    c.open()
    c.start_recording()
    time.sleep(3)
    c.vm.sh('pkill -f "DyoSnap.app/Contents/MacOS/ffmpeg "; true')
    c.wait_window("message window", 30, quick=True)
    c.shot("after ffmpeg was killed")  # first: the toast goes after 4 s
    c.wait("pill and frame gone", lambda: not c.bar() and not c.frame_windows(), 30)
    c.ok("pill and frame gone", True)
    c.eyes("a window shows a message starting with 'Recording stopped'; the camera icon is back in the menu bar")
