"""HOME: the start window (980 x 620, positions in ui.HOME and ui.THUMBS)."""
import os
import subprocess
import time

import common
import images
import ui
from cases_cap import MAGENTA as PICKED, two_windows
from cases_rec import record_button
from common import box_on, open_start, start_window, test_file, wait_start
from framework import AREA, FILES, MOVIES, SAND, SAVE, H, W, case

# The thumbnails' pictures.
MAGENTA, CYAN, ORANGE, PURPLE = (200, 30, 160), (20, 190, 200), (240, 130, 20), (110, 50, 190)


def age(c, name, seconds):
    c.vm.sh('touch -t "$(date -v-%dS +%%Y%%m%%d%%H%%M.%%S)" "%s/%s"' % (seconds, SAVE, name))


def solid(c, name, colour, seconds):
    """A picture of one colour in the save folder, `seconds` old."""
    local = os.path.join(c.env.tmp, name)
    subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "color=c=0x%02X%02X%02X:s=400x300" % colour,
                    "-vf", "format=rgb24", "-frames:v", "1", local], check=True, stdin=subprocess.DEVNULL,
                   timeout=60)
    with open(local, "rb") as f:
        c.vm.put(f.read(), "%s/%s" % (SAVE, name))
    age(c, name, seconds)


def clip_video(c, name, seconds):
    c.vm.sh('cp "$G/files/clip.mp4" "%s/%s"' % (SAVE, name))
    age(c, name, seconds)


def tile(c, name, settings=None):
    """Start window, then a click on one of its tiles or buttons."""
    win = open_start(c, settings)
    c.click(*ui.at(win, *ui.HOME[name]))
    return win


def closed(c, label="the start window closes"):
    c.wait("start window gone", lambda: not start_window(c), 15)
    c.ok(label, True)


def thumb(c, win, i, img=None):
    return (img or c.screen()).pixel(*ui.at(win, *ui.THUMBS[i]))


def wait_thumb(c, win, i, colour):
    c.wait("thumbnail %d" % (i + 1), lambda: images.near(thumb(c, win, i), colour, 25), 20)


@case("HOME-01", timeout=300)
def home01(c):
    c.reset()
    common.forget_settings(c)
    c.launch()
    win = wait_start(c)
    c.move(20, 620)
    c.settle()
    c.shot("first start")
    c.eq("size", "%dx%d" % (win["w"], win["h"]), "980x620")
    c.eyes("heading 'Capture something', the line below it, four tiles, 'Timed Capture (5 s)', "
           "'Open Picture…', the '…' button, 'Recent' with 'Open folder'")


@case("HOME-03", timeout=300)
def home03(c):
    tile(c, "tile_area")
    c.wait("area overlay", c.overlay, 25)
    c.ok("the start window closed before the drag", not start_window(c))
    c.settle_overlay()
    c.drag_overlay(*AREA)
    c.wait_window()
    c.wait("picture on the clipboard", c.clip_is_image, 15)
    clip = c.clip()
    c.eq("picture size", "%dx%d" % clip.size, "1001x521")
    share = images.share(clip, SAND)
    c.ok("it is the dragged area, without the start window", share > 0.99, "%.1f%% sand" % (100 * share))
    c.shot("editor")


@case("HOME-04", timeout=300)
def home04(c):
    c.reset()
    time.sleep(1)
    backdrop = c.screen()
    c.write_settings({"show_start_window": True})
    c.launch()
    win = wait_start(c)
    c.set_marker()
    c.click(*ui.at(win, *ui.HOME["tile_full"]))
    c.wait_window(timeout=30)
    c.wait("picture on the clipboard", c.clip_is_image, 20)
    c.eq("picture", c.clip_kind(), "image %dx%d" % (2 * W, 2 * H))
    rect = (win["x"] + 10, win["y"] + 10, win["x"] + win["w"] - 10, win["y"] + win["h"] - 10)
    n = images.differing(backdrop, images.load(c.clip_bytes(), half=True), rect)
    share = n / float((rect[2] - rect[0]) * (rect[3] - rect[1]))
    c.ok("no DyoSnap window where the start window was", share < 0.01, "%.1f%% differ from the desktop" % (100 * share))
    c.shot("editor")


@case("HOME-05", timeout=360)
def home05(c):
    c.reset()
    two_windows(c)
    c.write_settings({"show_start_window": True})
    c.launch()
    win = wait_start(c)
    c.click(*ui.at(win, *ui.HOME["tile_window"]))
    c.wait("window picker", lambda: c.vm.sh("pgrep -x screencapture >/dev/null && echo yes; true"), 15)
    closed(c)
    time.sleep(3)
    c.move(400, 350)  # a free part of the lower window
    time.sleep(3)
    c.shot("window picker")
    c.click(400, 350)
    c.wait_window(timeout=30)
    c.wait("picture on the clipboard", c.clip_is_image, 20)
    n, box = images.find(c.clip(), lambda r, g, b: images.near((r, g, b), PICKED, 8))
    size = (box[2] - box[0], box[3] - box[1]) if box else (0, 0)
    c.ok("the editor opens with the picked window", n > 0.97 * 1000 * 700 and size[0] <= 1000,
         "%dx%d of the window's colour" % size)
    c.shot("editor")


@case("HOME-06", timeout=300)
def home06(c):
    tile(c, "tile_record")
    c.wait("record overlay", c.overlay, 25)
    closed(c)
    time.sleep(3)
    img = c.shot("record overlay")
    c.ok("record area with a red Record button", record_button(c, img) is not None)
    c.key("escape")
    time.sleep(3)
    c.ok("Esc: no window stays open", not c.windows() and not c.overlay(), "%d windows" % len(c.windows()))


@case("HOME-07", timeout=300)
def home07(c):
    tile(c, "timed")
    start = time.time()
    closed(c)
    c.wait("timed picture", c.clip_is_image, 20)
    took = time.time() - start
    c.ok("taken after about 5 s", 4 <= took <= 9, "%.1f s" % took)
    c.wait_window(timeout=30)
    c.eq("the whole screen", c.clip_kind(), "image %dx%d" % (2 * W, 2 * H))
    c.shot("editor")


@case("HOME-08", timeout=300)
def home08(c):
    tile(c, "open_picture")
    common.wait_panel(c, "open dialog")
    c.ok("a file dialog opens", True)
    # A folder with every type and a text file: the dialog greys out what cannot be chosen.
    c.vm.sh('rm -rf "${G:?}/files/types"; mkdir -p "$G/files/types"\n'
            'for n in a.png b.jpg c.jpeg d.mp4 e.mov f.txt; do echo x > "$G/files/types/$n"; done')
    c.input("type", "/", "wait", 1.5, "key", "cmd+a", "type", common.guest_path(c, FILES + "/types/"), "wait", 1.5,
            "key", "return", "wait", 3, "key", "right", "wait", 2)  # into the selected folder
    c.shot("file dialog")
    common.panel_open(c, test_file("test.png"))
    ed = c.window_editor(SAND, "editor with test.png")
    size = (ed.pic[2] - ed.pic[0], ed.pic[3] - ed.pic[1])
    c.ok("the editor shows test.png", abs(size[0] - 792) <= 3 and abs(size[1] - 600) <= 3, "%dx%d points" % size)
    ed.park()
    c.shot("editor")
    c.eyes("png, jpg, jpeg, mp4 and mov can be chosen in the dialog, the txt file cannot; the top bar "
           "names the file")


@case("HOME-13", timeout=300)
def home13(c):
    win = open_start(c)
    c.eq("files", c.files() + [n for n in c.files(MOVIES) if n.endswith((".mp4", ".mov"))], [])
    c.move(20, 620)
    c.settle()
    img = c.shot("empty folders")
    x, y = win["x"], win["y"]
    background = img.pixel(x + 20, y + 500)
    share = images.share(img, background, (x + 40, y + 440, x + 940, y + 560), tol=4)
    c.ok("no thumbnails", share > 0.999, "%.1f%% plain background" % (100 * share))
    c.eyes("'Nothing saved yet.' under Recent")


@case("HOME-14", timeout=360)
def home14(c):
    c.reset()
    solid(c, "a.png", PURPLE, 500)
    solid(c, "b.png", ORANGE, 400)
    solid(c, "c.png", CYAN, 300)
    clip_video(c, "clip.mp4", 200)
    solid(c, "d.png", MAGENTA, 100)
    c.write_settings({"show_start_window": True})
    c.launch()
    win = wait_start(c)
    wait_thumb(c, win, 0, MAGENTA)
    wait_thumb(c, win, 2, CYAN)
    c.ok("newest picture first, third is the third newest", True)
    c.move(20, 620)
    time.sleep(3)
    img = c.shot("thumbnails")
    middle = thumb(c, win, 1, img)
    c.ok("the second has a play mark", min(middle) > 200, str(middle))
    c.eyes("no other thumbnail; each has its file name below; the second shows the video's first frame with a "
           "round play mark")


@case("HOME-15", timeout=420)
def home15(c):
    c.reset()
    clip_video(c, "clip.mp4", 200)
    solid(c, "d.png", MAGENTA, 100)
    c.write_settings({"show_start_window": True})
    c.launch()
    win = wait_start(c)
    wait_thumb(c, win, 0, MAGENTA)
    c.click(*ui.at(win, *ui.THUMBS[0]))
    c.window_editor(MAGENTA, "editor with the picture")
    c.ok("the picture opens in the editor", True)
    c.shot("editor")
    c.key("cmd+w")
    c.no_window()
    win = common.show_start(c)
    wait_thumb(c, win, 0, MAGENTA)
    c.wait("video thumbnail", lambda: min(thumb(c, win, 1)) > 200, 20)
    c.click(*ui.at(win, *ui.THUMBS[1]))
    c.wait("video window", lambda: (lambda w: w and c.is_video_window(w))(c.app_window()), 30)
    c.ok("the video opens in the video window", True)
    c.shot("video window")


def reopen(c):
    """The start window again while DyoSnap runs: "Open from Clipboard" without a picture
    opens it with a message."""
    c.set_clip_text("just text")
    common.tray(c, "clipboard")
    win = wait_start(c)
    time.sleep(6)  # the message goes away
    return win


@case("HOME-22", timeout=480)
def home22(c):
    c.reset()
    common.forget_settings(c)
    solid(c, "d.png", MAGENTA, 100)
    c.launch()
    win = wait_start(c)
    shown = lambda: c.settings().get("show_start_window", True)
    wait_thumb(c, win, 0, MAGENTA)
    c.eq("fresh: box ticked, visible in the default window", box_on(c, win), True)
    c.shot("fresh")
    for name, want in (("start_label", False), ("start_box", True)):
        c.click(*ui.at(win, *ui.HOME[name]))
        time.sleep(1)
        c.eq("click on %s: settings.json" % name, shown(), want)
        c.eq("click on %s: box" % name, box_on(c, win), want)
    # A new window, so that no click has set the focus: the box is the last in the tab order.
    c.key("cmd+w")
    c.no_window()
    win = common.show_start(c)
    c.move(20, 620)
    before = c.settle()
    c.key("shift+tab")
    time.sleep(1)
    after = c.shot("after Shift+Tab")
    x, y = ui.at(win, *ui.HOME["start_box"])
    n = images.differing(before, after, (x - 16, y - 16, x + 250, y + 16))
    c.ok("Shift+Tab draws something around the box", n > 50, "%d points" % n)
    c.key("space")
    time.sleep(1)
    c.eq("Space: settings.json", shown(), False)
    c.eq("Space: box", box_on(c, win), False)
    c.key("cmd+w")
    c.no_window()
    win = reopen(c)
    c.eq("reopened: box", box_on(c, win), False)
    c.eq("reopened: settings.json", shown(), False)
    c.shot("reopened")
    data = c.settings()
    data["appearance"] = "Light"
    c.stop_app()
    c.write_settings(data)
    common.relaunch(c)
    win = reopen(c)
    img = c.shot("light")
    level = images.brightness(img, (win["x"] + 4, win["y"] + 80, win["x"] + 36, win["y"] + 600))
    c.ok("light window", level > 180, "%.0f" % level)
    c.eq("light: box", box_on(c, win), False)
    c.eyes("a focus ring after Shift+Tab; the box and its label are readable in light mode")
