"""CAP: screenshots. The backdrop (guest/backdrop.js) has colour patches at known places;
a captured file has two pixels per screen point."""
import time

import common
import images
import ui
from framework import (AREA, AREA_PIXELS, BACK, BLUE, FILES, SAND, SAVE, SNAP_NAME, W, H, Stop, case)

COUNTER = (1200, 440, 1500, 510)  # the backdrop's counter, moves on request
SNAP_FILE = SNAP_NAME + r"\.png"
MAGENTA = (200, 30, 200)


def size_ok(c, img, want=AREA_PIXELS, label="picture"):
    """An area drag may include the last pixel row and column."""
    got = img.size if img else (0, 0)
    good = all(0 <= got[i] - want[i] <= 1 for i in (0, 1))
    return c.ok(label, good, "%dx%d" % got if good else "%dx%d (want %dx%d)" % (got + want))


def content(c, img, colour=SAND, label="picture is the chosen area", want=0.99):
    share = images.share(img, colour) if img else 0
    return c.ok(label, share >= want, "%.1f%% %s" % (100 * share, images.hexa(colour)))


def no_new_file(c):
    c.eq("files in save folder", c.files(), [])


def stays_closed(c, seconds=3.0, label="no window"):
    end = time.time() + seconds
    while time.time() < end:
        wins = c.app_windows()
        if wins:
            return c.ok(label, False, "a %dx%d window" % (wins[0]["w"], wins[0]["h"]))
        time.sleep(0.3)
    return c.ok(label, True)


def overlay_gone(c, label="overlay closed"):
    c.wait(label, lambda: not c.overlay(), 15)
    c.ok(label, True)


def clipboard_info(c):
    return c.vm.sh("osascript -e 'clipboard info'")


def pasted_in_textedit(c, colour=SAND):
    """The picture on the clipboard shows up when pasted into a rich text document."""
    win = c.textedit_paste()
    img = c.shot("pasted into TextEdit")
    n = images.count(img, colour, (win["x"], win["y"] + 30, win["x"] + win["w"], win["y"] + win["h"]), tol=8)
    c.ok("pastes into TextEdit", n > 2000, "%d points of the picture's colour" % n)
    c.vm.sh("pkill -x TextEdit; true")


@case("CAP-01")
def cap01(c):
    c.open()
    c.moving()
    c.open_overlay()
    first = c.shot("overlay")
    time.sleep(2.0)
    c.eq("frozen (points of the counter changed in 2 s)", images.differing(first, c.screen(), COUNTER), 0)
    c.input("press", AREA[0], AREA[1], "to", AREA[2], AREA[3], "wait", 2)
    c.ok("nothing taken before release", c.overlay() is not None and c.clip_kind() == "marker")
    c.input("release", AREA[2], AREA[3])
    win = c.wait_window()
    c.wait("picture on the clipboard", c.clip_is_image, 15)
    c.shot("editor")
    clip = c.clip()
    size_ok(c, clip, label="clipboard picture")
    content(c, clip)
    c.ok("clipboard info lists PNGf", "PNGf" in clipboard_info(c))
    box = ui.Editor(c, win, SAND).pic
    shown = (box[2] - box[0], box[3] - box[1])
    want = (clip.width // 2, clip.height // 2)
    c.ok("editor shows it", all(abs(shown[i] - want[i]) <= 2 for i in (0, 1)), "%dx%d points" % shown)
    no_new_file(c)


@case("CAP-02")
def cap02(c):
    c.open()
    patch = (1300, 800, 1600, 1000)
    before = images.brightness(c.screen(), patch)
    c.open_overlay()
    c.move(900, 640)
    # The VM puts the overlay on the screen seconds after the app has painted it, at times.
    c.wait("dimmed screen", lambda: images.brightness(c.screen(), patch) < before * 0.85, 30)
    time.sleep(3)
    img = c.shot("overlay, pointer at 900,640")
    now = images.brightness(img, patch)
    c.ok("dimmed", now < before * 0.85, "brightness %.0f -> %.0f" % (before, now))
    c.eyes("thin crosshair, round loupe with framed middle pixel, card with position and 6 hex digits "
           "without #, hint 'Drag to choose the area, Enter: whole screen, Esc: cancel'")
    c.key("escape")


@case("CAP-03")
def cap03(c):
    c.open()
    c.open_overlay()
    c.input("press", 720, 240, "to", 919, 359, "wait", 2)
    c.shot("dragging over the blue patch")
    c.input("release", 919, 359)
    c.wait_window()
    c.wait("picture on the clipboard", c.clip_is_image, 15)
    clip = c.clip()
    size_ok(c, clip, (398, 238), "saved picture")
    content(c, clip, BLUE)
    c.eyes("card while dragging shows %d × %d and the colour 285AD2" % clip.size)


@case("CAP-04")
def cap04(c):
    c.open()
    c.open_overlay()
    for i, (x, y) in enumerate(((2, 40), (W + 50, 40), (2, H + 50), (W + 50, H + 50))):
        c.move(x, y)
        time.sleep(2)
        c.shot("pointer at corner %d" % (i + 1))
    c.input("click", 900, 640, "wait", 2)
    c.ok("a click does nothing", c.overlay() is not None and c.clip_kind() == "marker")
    # Half a point is one pixel; with the last pixel included the area is 2 x 2 pixels.
    c.input("drag", 900, 640, 900.5, 640.5, "wait", 4)
    c.ok("a drag over 2 pixels is dropped, overlay stays", c.overlay() is not None and c.clip_kind() == "marker")
    c.drag_overlay(1700, 1000, W + 50, H + 50)
    c.wait_window()
    c.wait("picture on the clipboard", c.clip_is_image, 15)
    size = c.clip().size
    c.eq("drag past the edge includes the last pixel row", "%dx%d" % size, "440x400")
    c.eyes("loupe and card stay on screen at all four corners")


@case("CAP-05")
def cap05(c):
    c.open()
    c.open_overlay()
    c.input("press", AREA[0], AREA[1], "to", 500, 700)
    c.key("escape")
    c.input("release", 500, 700)
    overlay_gone(c, "Esc during a drag closes the overlay")
    stays_closed(c)
    c.input("key", "cmd+4", "key", "escape")
    time.sleep(6)
    c.ok("Command-4 and Esc at once: no overlay", c.overlay() is None)
    stays_closed(c, 1)
    c.eq("clipboard", c.clip_kind(), "marker")
    no_new_file(c)
    c.vm.sh('screencapture -x -C "$G/screen.png"')
    c.shots.append(c.keep(c.vm.get("$HOME/dyosnap-e2e/screen.png"), "1.png"))
    c.eyes("normal arrow pointer")


@case("CAP-06")
def cap06(c):
    c.open()
    c.open_overlay()
    c.key("return")
    c.wait_window(timeout=30)
    c.wait("picture on the clipboard", c.clip_is_image, 20)
    clip = c.clip()
    c.eq("Enter takes the whole screen", "%dx%d" % clip.size, "%dx%d" % (2 * W, 2 * H))
    content(c, clip, BACK, "shows the backdrop", 0.4)


def record_mode(c):
    """The record overlay has a red Record button in the middle of the frame."""
    x, y = ui.RECORD["record"]
    return images.red(c.screen(), (x - 60, y - 18, x + 40, y + 18)) > 500


@case("CAP-07")
def cap07(c):
    c.open()
    c.open_overlay()
    c.key("cmd+4")
    overlay_gone(c, "Command-4 again cancels")
    stays_closed(c, 2)
    c.open_overlay()
    c.key("cmd+3")
    c.wait("record overlay", lambda: record_mode(c), 25)
    c.ok("Command-3 switches to the record overlay", c.overlay() is not None)
    c.shot("switched to record")
    c.key("cmd+4")
    c.wait("screenshot overlay", lambda: c.overlay() and not record_mode(c), 25)
    time.sleep(2)
    c.ok("Command-4 switches back", c.overlay() is not None and not record_mode(c))
    c.shot("switched back")
    c.key("escape")
    overlay_gone(c)
    c.eyes("no flash of DyoSnap windows while switching")


WINDOW_KEY = {"window": {"cmd": False, "alt": True, "ctrl": True, "shift": False, "code": "KeyW"}}


def two_windows(c):
    c.vm.sh('nohup osascript -l JavaScript "$G/guest/windows.js" >/dev/null 2>&1 </dev/null & true')
    c.cleanup(lambda: c.vm.sh('pkill -f "guest/windows.js"; true'))
    c.wait("test windows", lambda: any(w["title"] == "DyoE2E above" for w in c.vm.windows()), 15)
    time.sleep(1.5)


def window_picker(c):
    """Start window capture and give the system's picker time to show."""
    c.key("ctrl+alt+w")
    c.wait("window picker", lambda: c.vm.sh("pgrep -x screencapture >/dev/null && echo yes; true"), 15)
    time.sleep(4)


@case("CAP-08")
def cap08(c):
    c.open({"keys": WINDOW_KEY})
    two_windows(c)
    window_picker(c)
    c.move(400, 350)  # a free part of the lower window
    time.sleep(3)
    c.shot("hovering the covered window")
    c.click(400, 350)
    c.wait_window(timeout=30)
    c.wait("picture on the clipboard", c.clip_is_image, 20)
    clip = c.clip()
    c.shot("editor")
    n, box = images.find(clip, lambda r, g, b: images.near((r, g, b), MAGENTA, 8))
    size = (box[2] - box[0], box[3] - box[1]) if box else (0, 0)
    # The corners are rounded, so a few points less than the 1000 x 700 of the content.
    c.ok("whole window content, also where it was covered", all(0 <= w - g <= 10 for g, w in zip(size, (1000, 700)))
         and n > 0.97 * 1000 * 700, "magenta %dx%d, %.1f%% of 1000x700" % (size + (n / 7000.0,)))
    order = [w["title"] if w["owner"] != "DyoSnap" else "editor" for w in c.vm.windows() if w["layer"] == 0]
    if "DyoE2E above" in order[:order.index("editor")]:
        c.note("the editor opened behind the other app's window")
    c.ok("with title bar and shadow", clip.width > 1040 and clip.height > 780, "picture %dx%d" % clip.size)
    c.eyes("the hovered window was highlighted; the picture has title bar and shadow")


def front_app(c):
    return c.vm.probe("front")


@case("CAP-34")
def cap34(c):
    """A window capture straight after a start without a window: the editor gets the focus."""
    c.open({"keys": WINDOW_KEY})
    c.eq("no window after the start", len(c.app_windows()), 0)
    c.vm.sh('printf aaa > "$G/front.txt"; open -F -a TextEdit "$G/front.txt"')
    c.cleanup(lambda: c.vm.sh("pkill -x TextEdit; true"))
    text = c.wait("TextEdit window", lambda: next((w for w in c.vm.windows()
                                                   if w["owner"] == "TextEdit" and w["layer"] == 0), None), 15)
    time.sleep(1.5)
    spot = (text["x"] + text["w"] // 2, text["y"] + text["h"] // 2)
    c.click(*spot)
    c.key("cmd+down")  # type at the end
    window_picker(c)
    c.click(*spot)
    win = c.wait_window(timeout=30)
    c.wait("picture on the clipboard", c.clip_is_image, 20)
    time.sleep(2)
    front = c.eq("app in front", front_app(c), "DyoSnap")
    order = [w["owner"] for w in c.vm.windows() if w["layer"] == 0 and w["owner"] in ("DyoSnap", "TextEdit")]
    c.ok("editor above TextEdit", order[:1] == ["DyoSnap"], " > ".join(order))
    c.type("r")  # the rectangle tool; no click into the editor before
    time.sleep(1)
    if front:
        x, y = win["x"] + win["w"] // 2, win["y"] + win["h"] // 2
        c.drag(x - 80, y - 50, x + 80, y + 50)
        c.move(20, 620)
        time.sleep(3)
        img = c.shot("editor")
        edge = images.red(img, (x - 40, y - 56, x + 40, y - 44))
        middle = images.red(img, (x - 20, y - 15, x + 20, y + 15))
        c.ok("R reached the editor: a rectangle", edge > 40 and middle == 0,
             "red points on the top edge %d, in the middle %d" % (edge, middle))
    else:
        c.shot("editor behind")
    c.vm.sh("open -a TextEdit")
    c.wait("TextEdit in front", lambda: front_app(c) == "TextEdit", 10)
    time.sleep(1)
    c.key("cmd+a", "cmd+c")
    time.sleep(1)
    c.eq("TextEdit's text", c.clip_text(), "aaa")
    for n in (1, 2, 3):  # DyoSnap pulled back in some tries only
        switch_away(c, n)


def switch_away(c, n):
    """Switch to TextEdit as soon as the editor has the focus: DyoSnap must not take it back."""
    c.restart()  # without a window again
    c.vm.sh("open -a TextEdit")
    c.wait("TextEdit in front", lambda: front_app(c) == "TextEdit", 10)
    text = next(w for w in c.vm.windows() if w["owner"] == "TextEdit" and w["layer"] == 0)
    spot = (text["x"] + text["w"] // 2, text["y"] + text["h"] // 2)
    c.click(*spot)
    c.key("right")  # drop the selection
    c.vm.sh('rm -f "$G/switch.txt"; nohup osascript -l JavaScript "$G/guest/switch.js" '
            '>"$G/switch.txt" 2>&1 </dev/null & true')
    window_picker(c)
    c.click(*spot)
    out = c.wait("switch to TextEdit", lambda: c.vm.sh('cat "$G/switch.txt" 2>/dev/null; true'), 45)
    c.eq("switch %d" % n, out, "switched")
    time.sleep(1.5)
    c.eq("app in front after switch %d" % n, front_app(c), "TextEdit")
    c.type("b")
    c.key("cmd+a", "cmd+c")
    time.sleep(1)
    c.eq("TextEdit's text after switch %d" % n, c.clip_text(), "aaa" + "b" * n)


@case("CAP-09")
def cap09(c):
    c.open({"keys": WINDOW_KEY})
    window_picker(c)
    c.key("escape")
    c.wait("picker gone", lambda: not c.vm.sh("pgrep -x screencapture; true"), 15)
    c.ok("picker closed by Esc", True)
    stays_closed(c, 4)
    c.eq("clipboard", c.clip_kind(), "marker")
    no_new_file(c)


@case("CAP-11")
def cap11(c):
    c.open()
    c.move(340, 300)  # on the red patch: a pointer in the picture would cover part of it
    time.sleep(1)
    c.full_shot()
    clip = c.clip()
    c.eq("picture size", "%dx%d" % clip.size, "%dx%d" % (2 * W, 2 * H))
    share = images.share(clip, (220, 40, 40), (660, 580, 720, 640), tol=4)
    c.ok("pointer area is plain red", share == 1.0, "%.1f%%" % (100 * share))
    c.ok("editor open", c.app_window() is not None)
    c.shot("editor")


@case("CAP-12")
def cap12(c):
    c.open({"delay_secs": 3})
    menu = (110, 40, 300, 250)  # below Finder's "File" menu
    empty = c.screen()
    start = time.time()
    c.key("cmd+2")
    c.click(124, 13)
    time.sleep(0.5)
    opened = c.screen()
    c.ok("menu open in another app", images.differing(empty, opened, menu) > 2000)
    early = c.clip_is_image()
    elapsed = time.time() - start
    c.wait("the timed picture", c.clip_is_image, 25)
    taken = time.time() - start
    c.ok("taken after about 3 s", not (early and elapsed < 2.8) and 2.8 <= taken <= 12,
         "picture there after %.0f s" % taken)
    clip = images.load(c.clip_bytes(), half=True)
    c.ok("the open menu is in the picture", images.differing(clip, opened, menu) < 500
         and images.differing(clip, empty, menu) > 2000)
    c.key("escape")


@case("CAP-13")
def cap13(c):
    c.open({"delay_secs": 10})
    c.key("cmd+2")
    time.sleep(2)
    c.key("cmd+2")
    time.sleep(13)
    c.eq("clipboard 13 s later", c.clip_kind(), "marker")
    c.ok("no window", not c.app_windows())
    no_new_file(c)


def no_home_in(c, clip):
    """The home window is dark; the backdrop behind it is light."""
    w, h = clip.size
    dark = images.find(clip, lambda r, g, b: images.near((r, g, b), (27, 28, 32), 8), (940, 280, 2900, 1500))[0]
    share = dark / (1960.0 * 1220.0)
    return c.ok("start window not in the picture", share < 0.01, "%.1f%% window background" % (100 * share))


def home_window(c):
    c.wait_window("start window")
    win = c.app_window()
    if (win["w"], win["h"] >= 600) != (980, True):
        raise Stop("no start window, but %dx%d" % (win["w"], win["h"]))
    return win


@case("CAP-14", timeout=300)
def cap14(c):
    c.open({"show_start_window": True})
    win = home_window(c)
    c.shot("start window")
    c.click(*ui.at(win, *ui.HOME["timed"]))
    c.wait("the timed picture", c.clip_is_image, 30)
    no_home_in(c, c.clip())
    for tile in ("tile_full", "tile_area", "tile_window"):
        c.restart()
        win = home_window(c)
        c.set_marker()
        c.click(*ui.at(win, *ui.HOME[tile]))
        if tile == "tile_full":
            c.wait("the full screen picture", c.clip_is_image, 30)
            no_home_in(c, c.clip())
        elif tile == "tile_area":
            c.wait("area overlay", c.overlay, 25)
            time.sleep(3)
            c.ok("start window closed for the area", not any(w["w"] == 980 for w in c.app_windows()))
            c.shot("area overlay from the start window")
            c.key("escape")
        else:
            c.wait("window picker", lambda: c.vm.sh("pgrep -x screencapture; true"), 15)
            time.sleep(3)
            c.ok("start window closed for the window picker", not any(w["w"] == 980 for w in c.app_windows()))
            c.key("escape")
    c.eyes("the button reads 'Timed Capture (5 s)'; the start window is not in the frozen area picture")


@case("CAP-15")
def cap15(c):
    c.open()
    area = (1150, 420, 1650, 720)  # holds the counter and the moving square
    common.tray(c, "previous")
    c.wait("overlay on the first call", c.overlay, 20)
    time.sleep(3)
    c.ok("first call works like Capture Area", c.overlay() is not None)
    c.drag_overlay(*area)
    c.wait_window()
    c.wait("picture on the clipboard", c.clip_is_image, 15)
    first = c.clip()
    size_ok(c, first, (1000, 600), "first picture")
    c.key("cmd+w")
    c.no_window()
    c.moving()
    time.sleep(2)
    c.moving(False)
    c.set_marker()
    common.tray(c, "previous")
    c.wait("second picture without an overlay", c.clip_is_image, 25)
    c.ok("no overlay the second time", c.overlay() is None)
    second = c.clip()
    size_ok(c, second, first.size, "same area again")  # it may come back 1 pixel larger
    changed = images.differing(first, second)
    c.ok("new screen content", changed > 1000, "%d pixels differ" % changed)


@case("CAP-16")
def cap16(c):
    c.open()
    c.capture()
    first = c.clip().size
    c.key("cmd+w")
    c.no_window()
    c.set_marker()
    c.full_shot()
    c.key("cmd+w")
    c.no_window()
    c.set_marker()
    common.tray(c, "previous")
    c.wait("previous area picture", c.clip_is_image, 25)
    clip = c.clip()
    size_ok(c, clip, first, "previous repeats the area")
    content(c, clip)


@case("CAP-17")
def cap17(c):
    c.open({"after_capture": "SaveAndCopy"})
    c.open_overlay()
    c.drag_overlay(*AREA)
    path = c.wait_file(SAVE, SNAP_FILE)
    c.note("file " + path.rsplit("/", 1)[-1])
    size_ok(c, c.picture(path), label="file")
    c.wait("picture on the clipboard", c.clip_is_image, 10)
    size_ok(c, c.clip(), label="clipboard")
    time.sleep(1)
    c.shot("after the capture")
    stays_closed(c)
    c.eyes("notification 'DyoSnap Saved' with the path (only if the VM allows DyoSnap notifications)")


@case("CAP-18")
def cap18(c):
    c.open({"after_capture": "CopyOnly"})
    c.open_overlay()
    c.drag_overlay(*AREA)
    c.wait("picture on the clipboard", c.clip_is_image, 15)
    size_ok(c, c.clip(), label="clipboard")
    stays_closed(c)
    no_new_file(c)
    pasted_in_textedit(c)
    common.tray(c, "latest")
    ed = c.window_editor(SAND, "Open Latest Image")
    shown = (ed.pic[2] - ed.pic[0], ed.pic[3] - ed.pic[1])
    c.ok("Open Latest Image shows the picture", abs(shown[0] - 500) <= 2 and abs(shown[1] - 260) <= 2,
         "%dx%d points" % shown)


@case("CAP-19")
def cap19(c):
    c.open({"autosave": True})
    c.capture()
    path = c.wait_file(SAVE, SNAP_FILE)
    c.ok("editor open", c.app_window() is not None)
    size_ok(c, c.picture(path), label="file already saved")


@case("CAP-20")
def cap20(c):
    sizes, errors = [], []
    for quality in (10, 100):
        c.open({"after_capture": "SaveAndCopy", "format": "Jpg", "jpeg_quality": quality})
        c.key("alt+cmd+6")
        path = c.wait_file(SAVE, SNAP_NAME + r"\.jpg", 40)
        c.wait("picture on the clipboard", c.clip_is_image, 20)
        c.ok("quality %d is JPEG" % quality, c.file_type(path).startswith("JPEG"), c.file_type(path).split(",")[0])
        sizes.append(int(c.vm.sh('stat -f %%z "%s"' % path)))
        errors.append(images.differing(c.picture(path), c.clip(), tol=8))
    c.ok("quality 10 is clearly smaller", sizes[0] < 0.6 * sizes[1], "%d / %d bytes" % tuple(sizes))
    c.ok("quality 10 is worse", errors[0] > 2 * errors[1], "%d / %d pixels off the original" % tuple(errors))
    c.ok("clipboard still PNG", "PNGf" in clipboard_info(c))


@case("CAP-21")
def cap21(c):
    c.open({"after_capture": "SaveAndCopy", "name_template": "%T a/b:c %y"})
    c.key("alt+cmd+6")
    name = c.wait_file(SAVE, None, 40).rsplit("/", 1)[-1]
    year = c.vm.sh("date +%y")
    c.eq("name", name, "Screenshot a-b-c %s.png" % year)
    c.open({"after_capture": "SaveAndCopy", "name_template": "Fixed"})
    c.open_overlay()
    c.drag_overlay(*AREA)
    first = c.wait_file(SAVE, r"Fixed\.png")
    before = c.checksum(first)
    c.set_marker()
    c.open_overlay()
    c.drag_overlay(720, 240, 920, 360)
    c.wait_file(SAVE, r"Fixed \(2\)\.png")
    c.eq("files", c.files(), ["Fixed (2).png", "Fixed.png"])
    c.eq("first file unchanged", c.checksum(first), before)


@case("CAP-22")
def cap22(c):
    c.open({"shrink_retina": True})
    c.full_shot()
    c.eq("full screen picture", "%dx%d" % c.clip().size, "%dx%d" % (W, H))


@case("CAP-23")
def cap23(c):
    c.open({"clip_format": "Tiff"})
    c.open_overlay()
    c.drag_overlay(*AREA)
    c.wait_window()
    # "clipboard info" also lists the types macOS can convert to, so the pasteboard itself is read.
    c.wait("TIFF on the clipboard", lambda: "public.tiff " in c.clip_info(), 15)
    c.ok("TIFF on the clipboard", True)
    c.ok("no PNG", "public.png " not in c.clip_info(), c.clip_info().replace("\n", ", "))


@case("CAP-24", timeout=300)
def cap24(c):
    for image in (True, False):
        c.open({"after_capture": "SaveAndCopy", "copy_path": True, "copy_image": image})
        c.open_overlay()
        c.drag_overlay(*AREA)
        path = c.wait_file(SAVE, SNAP_FILE)
        full = common.guest_path(c, path)
        c.wait("path on the clipboard", lambda: c.clip_text() == full, 10)
        c.ok("path as text (Copy the image %s)" % ("on" if image else "off"), True)
        time.sleep(1)
        c.ok("picture %son the clipboard" % ("" if image else "not "), c.clip_is_image() == image,
             "clipboard info: " + ("PNGf" if "PNGf" in clipboard_info(c) else "no picture"))


@case("CAP-26", timeout=360)
def cap26(c):
    area = (560, 140, 1360, 760)  # where the editor and Settings are
    for mode in ("OpenEditor", "CopyOnly"):
        c.open()
        clean = c.screen()
        c.capture()
        c.key("cmd+,")
        c.wait("Settings window", c.settings_window, 15)
        time.sleep(2)
        if mode == "CopyOnly":  # changed while editor and Settings are open
            c.stop_app()
            c.write_settings({"after_capture": "CopyOnly"})
            c.launch()
            c.open_file(common.test_file("test.png"))
            c.wait_window()
            c.key("cmd+,")
            c.wait("Settings window", c.settings_window, 15)
            time.sleep(2)
        c.eq("windows open before (%s)" % mode, len(c.app_windows()), 2)
        c.set_marker()
        c.open_overlay()
        c.ok("no DyoSnap window under the overlay (%s)" % mode, not c.app_windows())
        c.shot("overlay (%s)" % mode)
        c.drag_overlay(*area)
        c.wait("picture on the clipboard", c.clip_is_image, 15)
        picture = images.load(c.clip_bytes(), half=True)
        part = clean.crop((area[0], area[1], area[0] + picture.width, area[1] + picture.height))
        off = images.differing(picture, part)
        c.ok("windows not in the picture (%s)" % mode, off < 500, "%d points differ from the backdrop" % off)
        if mode == "OpenEditor":
            c.wait_window()
            time.sleep(2)
            c.eq("windows afterwards", len(c.app_windows()), 1)
            c.ok("it is the editor", c.settings_window() is None)
        else:
            stays_closed(c, label="no window afterwards")


@case("CAP-27")
def cap27(c):
    c.open({"after_capture": "SaveAndCopy"})
    c.vm.sh('rmdir "%s"; true' % SAVE)
    c.ok("folder removed first", c.vm.sh('[ -e "%s" ] || echo gone; true' % SAVE) == "gone")
    c.open_overlay()
    c.drag_overlay(*AREA)
    c.wait_file(SAVE, SNAP_FILE)
    c.ok("folder made again and holds the file", len(c.files()) == 1)


@case("CAP-28")
def cap28(c):
    c.open({"after_capture": "SaveAndCopy"})
    c.vm.sh('chmod 500 "%s"' % SAVE)
    c.cleanup(lambda: c.vm.sh('chmod 700 "%s"' % SAVE))
    c.open_overlay()
    c.drag_overlay(*AREA)
    c.wait("picture on the clipboard", c.clip_is_image, 15)
    size_ok(c, c.clip(), label="clipboard holds the picture")
    time.sleep(3)
    c.ok("app still runs", c.running())
    c.eq("files in the read only folder", c.files(), [])
    c.shot("after the capture")
    c.eyes("no 'Saved' notification; note whether any error is visible")


EXTRA_KEY = {"folder1": {"cmd": False, "alt": True, "ctrl": True, "shift": False, "code": "KeyE"}}


@case("CAP-29", timeout=300)
def cap29(c):
    folder = c.env.home + "/dyosnap-e2e/extra"
    remove = 'rm -rf "${G:?}/extra"'
    c.vm.sh(remove + '; mkdir "$G/extra"')
    c.cleanup(lambda: c.vm.sh(remove))
    c.open({"extra_dirs": [{"id": 1, "path": folder}], "keys": EXTRA_KEY})
    c.vm.sh('rmdir "$G/extra"')
    c.open_overlay("ctrl+alt+e")
    c.drag_overlay(*AREA)
    c.wait_file(folder, SNAP_FILE)
    c.ok("folder made again and holds the file", len(c.files(folder)) == 1)
    c.wait("picture on the clipboard", c.clip_is_image, 10)
    c.vm.sh(remove + '; echo plain > "$G/extra"')
    before = c.checksum(folder)
    c.set_marker()
    c.open_overlay("ctrl+alt+e")
    c.drag_overlay(*AREA)
    c.wait("picture on the clipboard", c.clip_is_image, 15)
    size_ok(c, c.clip(), label="second time: clipboard holds the picture")
    time.sleep(1)
    c.shot("after the capture with a file in place of the folder")
    c.ok("the plain file is untouched", c.checksum(folder) == before)
    c.eq("files in save folder", c.files(), [])
    c.ok("app still runs", c.running())
    c.eyes("note whether an error 'Could not create' is visible")


@case("CAP-32")
def cap32(c):
    c.open()
    c.vm.sh('f="$G/full.txt"; echo "full screen app" > "$f"; open -F -a TextEdit "$f"')
    c.cleanup(lambda: c.vm.sh("pkill -x TextEdit; true"))
    c.wait("TextEdit window", lambda: any(w["owner"] == "TextEdit" for w in c.vm.windows()), 15)
    time.sleep(2)
    c.key("ctrl+cmd+f")
    c.wait("TextEdit full screen", lambda: any(w["owner"] == "TextEdit" and w["w"] == W for w in c.vm.windows()), 20)
    time.sleep(4)
    c.open_overlay()
    c.shot("overlay over a full screen app")
    c.drag_overlay(2, 2, W + 50, H + 50)
    c.wait("picture on the clipboard", c.clip_is_image, 20)
    clip = c.clip()
    c.ok("the whole screen can be taken", clip.width >= 2 * W - 5 and clip.height >= 2 * H - 5, "%dx%d" % clip.size)
    c.eyes("the overlay lies above the full screen app; menu bar and Dock area are not covered separately")


@case("CAP-33")
def cap33(c):
    c.open()
    c.start_recording()
    c.key("cmd+4", "alt+cmd+6", "cmd+2")
    time.sleep(9)
    c.ok("no overlay", c.overlay() is None)
    c.ok("recording goes on", c.recording() and c.bar() is not None)
    c.eq("clipboard", c.clip_kind(), "marker")
    c.shot("while recording")
    c.bar_click("cancel")
    c.wait("recorder gone", lambda: not c.recording(), 20)
