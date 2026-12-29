"""CAP: screenshots."""
import os
import re
import time

import images
import ui
from common import settings_window
from framework import AREA, BLUE, GREEN, H, SNAP_NAME, W, Stop, case

SIZE = (AREA[2] - AREA[0], AREA[3] - AREA[1])  # the app may include the last pixel row


def size_ok(c, img, want=SIZE, label="picture"):
    got = img.size if img else (0, 0)
    good = all(0 <= got[i] - want[i] <= 1 for i in (0, 1))
    return c.ok(label, good, "%dx%d" % got if good else "%dx%d (want %dx%d)" % (got + want))


def no_new_file(c):
    c.eq("files in save folder", c.files(), [])


def stays_closed(c, seconds=2.0, label="no window"):
    end = time.time() + seconds
    while time.time() < end:
        wins = c.windows()
        if wins:
            return c.ok(label, False, "a %dx%d window" % (wins[0]["w"], wins[0]["h"]))
        time.sleep(0.2)
    return c.ok(label, True)


def full_shot(c, key="f"):
    c.be.key("Super", "Shift", key)
    win = c.wait_window()
    c.wait("picture on the clipboard", c.clip_is_image, 10)
    return win


@case("CAP-01")
def cap01(c):
    c.open(scene=("--moving",))
    c.open_overlay()
    first = c.shot("overlay")
    time.sleep(1.0)
    c.eq("frozen (pixels changed in 1 s)", images.differing(first, c.screen()), 0)
    c.be.drag(*AREA, release=False)
    time.sleep(1.0)
    c.ok("nothing taken before release", c.overlay() is not None and c.clip_kind() == "marker")
    c.be.up()
    win = c.wait_window()
    c.wait("picture on the clipboard", c.clip_is_image)
    after = c.shot("editor")
    clip = c.clip()
    size_ok(c, clip, label="clipboard image/png")
    area = images.share(clip, BLUE) + images.share(clip, (255, 255, 0))  # the moving square may pass through
    c.ok("picture is the chosen area", area > 0.99, "%.0f%% blue and moving square" % (100 * area))
    box = ui.Editor(c, win, BLUE).find(BLUE, after)
    shown = (box[2] - box[0], box[3] - box[1])
    c.eq("editor shows it", "%dx%d" % shown, "%dx%d" % clip.size)
    no_new_file(c)


@case("CAP-02")
def cap02(c):
    c.open()
    before = images.brightness(c.screen(), (100, 600, 400, 900))
    c.open_overlay()
    c.be.move(600, 300)
    c.settle()
    img = c.shot("overlay, pointer at 600,300")
    now = images.brightness(img, (100, 600, 400, 900))
    c.ok("dimmed", now < before * 0.85, "brightness %.0f -> %.0f" % (before, now))
    c.eyes("crosshair, round loupe, card with position and colour, hint 'Drag to choose the area, "
           "Enter: whole screen, Esc: cancel', no mouse pointer in the frozen picture")
    c.be.key("Escape")


@case("CAP-03")
def cap03(c):
    c.open()
    c.open_overlay()
    c.be.drag(*AREA, release=False)
    c.settle()
    c.shot("during the drag, card with size")
    c.be.up()
    c.wait_window()
    c.wait("picture on the clipboard", c.clip_is_image)
    clip = c.clip()
    size_ok(c, clip, label="clipboard")
    c.ok("colour matches the patch", images.share(clip, BLUE, tol=2) == 1.0, images.hexa(images.pixel(clip, 50, 50)))
    c.be.key("Control", "s")
    path = c.wait_file(c.env.save)
    saved = images.load(path)
    c.eq("saved file size", "%dx%d" % saved.size, "%dx%d" % clip.size)
    c.eyes("the card shows %d x %d; 200 %% scaling not checked" % clip.size)


@case("CAP-04")
def cap04(c):
    c.open()
    before = c.screen()
    c.open_overlay()
    c.be.click(900, 800)
    time.sleep(0.6)
    c.ok("click does nothing", c.overlay() is not None and c.clip_kind() == "marker")
    c.be.drag(900, 800, 902, 802, steps=2)
    time.sleep(0.8)
    c.ok("2 px drag is dropped", c.overlay() is not None and c.clip_kind() == "marker")
    c.be.drag(1700, 900, W - 1, H - 1)
    c.wait_window()
    c.wait("picture on the clipboard", c.clip_is_image)
    clip = c.clip()
    size_ok(c, clip, (W - 1700, H - 900), "to the corner")
    off = images.differing(clip, before.crop((1700, 900, W, H)))
    c.ok("reaches the last pixel", off is not None and off < 600, "%s pixels differ (clock)" % off)
    c.shot("editor")
    c.eyes("200 % scaling not checked")


@case("CAP-05")
def cap05(c):
    c.open()
    c.open_overlay()
    c.be.drag(*AREA, release=False)
    c.settle()
    c.shot("during the drag")
    c.be.key("Escape")
    c.be.up()
    c.no_window(5)
    c.ok("overlay closed, no window", True)
    c.eq("clipboard", c.clip_kind(), "marker")
    no_new_file(c)
    c.open_overlay()
    c.ok("same key works again at once", c.overlay() is not None)
    c.shot("overlay again")
    c.be.key("Escape")
    c.no_window(5)
    c.be.input_close()
    time.sleep(1)
    c.shot("after Escape, no input session")
    c.eyes("last picture: no screen sharing indicator in the panel")


@case("CAP-06")
def cap06(c):
    c.open()
    before = c.screen()
    c.open_overlay()
    c.be.key("Return")
    c.wait_window()
    c.wait("picture on the clipboard", c.clip_is_image)
    clip = c.clip()
    c.eq("picture", "%dx%d" % clip.size, "%dx%d" % (W, H))
    off = images.differing(clip, before)
    c.ok("is the whole screen", off < 3000, "%d pixels differ from the screen" % off)


@case("CAP-07")
def cap07(c):
    c.open()
    c.open_overlay()
    c.be.key("Super", "Shift", "c")
    c.no_window(5)
    c.ok("same key cancels", c.clip_kind() == "marker")
    c.open_overlay()
    red = images.red(c.screen(), (800, 520, 905, 560))
    c.be.key("Super", "Shift", "v")
    c.until(lambda: c.overlay() and images.red(c.screen(), (800, 520, 905, 560)) > 800, 1.5)
    img = c.shot("after Super+Shift+V")
    now = images.red(img, (800, 520, 905, 560))
    c.ok("record overlay replaced it", c.overlay() is not None and now > 800 > red, "Record button red px %d" % now)
    c.be.key("Escape")


@case("CAP-08")
def cap08(c):
    c.open()
    c.be.key("Super", "Shift", "w")
    if c.be.name == "kde":
        c.wait("overlay", c.overlay)
        c.be.move(600, 300)
        c.settle()
        c.shot("window highlighted")
        target = c.scene_window()
        c.be.click(600, 300)
        c.wait_window()
        c.wait("picture on the clipboard", c.clip_is_image)
        clip = c.clip()
        c.eq("picture is the window with title bar", "%dx%d" % clip.size, "%dx%d" % (target["w"], target["h"]))
        c.shot("editor")
        c.eyes("hint 'Click a window, Drag for an area, Esc: cancel' and the highlight")
    else:
        c.window_picker()
        c.shot("GNOME picker")
        c.be.key("Return")
        c.wait("picture on the clipboard", c.clip_is_image, 15)
        c.wait_window()
        clip = c.clip()
        c.note("clipboard image/png %dx%d" % clip.size)
        c.shot("editor")
        c.eyes("GNOME's picker took the shot and the editor shows it")


@case("CAP-09")
def cap09(c):
    c.open()
    before = c.screen()
    c.be.key("Super", "Shift", "w")
    c.window_picker()
    c.shot("picker or overlay")
    c.be.key("Escape")
    time.sleep(2)
    after = c.screen()
    off = images.differing(before, after, (0, 100, W, H - 100))
    c.ok("picker closed", off < 2000, "%d pixels differ from before" % off)
    c.ok("no window", not c.windows())
    c.eq("clipboard", c.clip_kind(), "marker")
    no_new_file(c)


@case("CAP-10", desktops=("kde",))
def cap10(c):
    c.open()
    c.be.key("Super", "Shift", "w")
    c.wait("overlay", c.overlay)
    c.settle()
    c.be.drag(*AREA)
    c.wait_window()
    c.wait("picture on the clipboard", c.clip_is_image)
    size_ok(c, c.clip(), label="dragged area")


@case("CAP-11")
def cap11(c):
    spot = (598, 296, 640, 340)
    for on in (True, False):
        c.open({"capture_cursor": on})
        before = c.screen()
        c.be.move(600, 300)
        time.sleep(0.5)
        full_shot(c)
        clip = c.clip()
        c.keep(c.clip_bytes(), "picture-cursor-%s.png" % ("on" if on else "off"))
        c.shot("editor, capture cursor %s" % on)
        c.eq("cursor %s: size" % ("on" if on else "off"), "%dx%d" % clip.size, "%dx%d" % (W, H))
        plain = images.share(clip, BLUE, spot)
        if on:
            c.ok("pointer in picture", plain < 0.97, "%.0f%% of the spot covered" % (100 - 100 * plain))
        else:
            c.ok("no pointer in picture", plain > 0.999, "%.0f%% of the spot covered" % (100 - 100 * plain))
            off = images.differing(clip, before, (0, 100, W, H - 100))
            c.ok("not dimmed, no DyoSnap in it", off < 500, "%d pixels differ from the screen" % off)


@case("CAP-12")
def cap12(c):
    c.open({"delay_secs": 3}, scene=("--menu",))
    region = (1100, 150, 1850, 450)
    c.until(lambda: images.share(c.screen(), GREEN, region) < 0.9, 1)  # the menu pops up late
    c.settle()
    img = c.shot("menu open in the other app")
    if images.share(img, GREEN, region) >= 0.9:
        raise Stop("the menu of the other app did not open")
    start = time.time()
    c.be.key("Super", "Shift", "t")
    time.sleep(1.5)
    c.ok("nothing taken after 1.5 s", not c.windows() and c.clip_kind() == "marker")
    c.wait("picture on the clipboard", c.clip_is_image, 8)
    took = time.time() - start
    c.ok("captured after", 2.8 <= took <= 6, "%.1f s (delay 3 s)" % took)
    c.wait_window()
    clip = c.clip()
    menu = images.share(clip, GREEN, region) < 0.9
    c.note("menu still in the picture: %s" % ("yes" if menu else "no"))
    c.keep(c.clip_bytes(), "picture.png")


@case("CAP-13")
def cap13(c):
    c.open({"delay_secs": 10})
    c.be.key("Super", "Shift", "t")
    time.sleep(2)
    c.be.key("Super", "Shift", "t")
    time.sleep(11)
    c.ok("cancelled: nothing after 11 s", not c.windows() and c.clip_kind() == "marker", c.clip_kind())
    no_new_file(c)


@case("CAP-15")
def cap15(c):
    c.open()
    c.open_overlay("g")
    c.ok("first call opens the overlay", c.overlay() is not None)
    c.shot("first Super+Shift+G")
    c.be.drag(*AREA)
    c.wait_window()
    c.wait("picture on the clipboard", c.clip_is_image)
    first = c.clip()
    size_ok(c, first, label="first")
    c.scene("--swap")
    c.set_marker()
    c.be.key("Super", "Shift", "g")
    chose = False
    end = time.time() + 6
    while time.time() < end and not c.clip_is_image():
        chose = chose or c.overlay() is not None
        time.sleep(0.2)
    c.wait_window()
    second = c.clip()
    c.shot("second Super+Shift+G")
    c.ok("no choosing the second time", not chose)
    c.eq("same size", "%dx%d" % second.size, "%dx%d" % first.size)
    c.ok("new content of the same area", images.share(second, GREEN) > 0.99, images.hexa(images.pixel(second, 9, 9)))


@case("CAP-16")
def cap16(c):
    c.open()
    c.capture()
    first = c.clip()
    c.set_marker()
    full_shot(c)
    c.eq("full screen in between", "%dx%d" % c.clip().size, "%dx%d" % (W, H))
    c.set_marker()
    full_shot(c, "g")
    c.eq("G takes the chosen area", "%dx%d" % c.clip().size, "%dx%d" % first.size)


def save_capture(c, area=AREA):
    """Capture in a mode that opens no window and return the new file."""
    c.open_overlay()
    c.be.drag(*area)
    path = c.wait_file(c.env.save)
    c.wait("overlay closed", lambda: not c.overlay(), 5)
    return path


@case("CAP-17")
def cap17(c):
    c.open({"after_capture": "SaveAndCopy"})
    c.watch_notifications()
    path = save_capture(c)
    c.saved_notification(path)
    c.shot("after the capture")
    name = os.path.basename(path)
    c.ok("file name", re.fullmatch(SNAP_NAME + r"\.png", name) is not None, name)
    size_ok(c, images.load(path), label="file")
    size_ok(c, c.clip(), label="clipboard image/png")
    stays_closed(c, 1.5, "no window")


@case("CAP-18")
def cap18(c):
    c.open({"after_capture": "CopyOnly"})
    c.open_overlay()
    c.be.drag(*AREA)
    c.wait("picture on the clipboard", c.clip_is_image)
    stays_closed(c, 2.0)
    size_ok(c, c.clip(), label="pasted by another program")
    no_new_file(c)
    c.be.key("Super", "Shift", "e")
    ed = c.window_editor(BLUE, "Open Latest Image")
    img = c.shot("Open Latest Image")
    size_ok(c, img.crop(ed.pic), label="Open Latest Image shows it")


@case("CAP-19")
def cap19(c):
    c.open({"autosave": True})
    win = c.capture()
    path = c.wait_file(c.env.save)
    c.ok("editor open", win is not None, "%dx%d" % (win["w"], win["h"]))
    size_ok(c, images.load(path), label="file already saved")
    c.shot("editor")


@case("CAP-20")
def cap20(c):
    sizes = []
    for quality in (10, 100):
        c.open({"after_capture": "SaveAndCopy", "format": "Jpg", "jpeg_quality": quality})
        c.be.key("Super", "Shift", "f")
        path = c.wait_file(c.env.save)
        with open(path, "rb") as f:
            head = f.read(3)
        c.ok("quality %d: .jpg is JPEG" % quality, path.endswith(".jpg") and head == b"\xff\xd8\xff")
        sizes.append(os.path.getsize(path))
        c.wait("clipboard", c.clip_is_image)
        c.ok("clipboard image/png", c.clip_is_image())
    c.ok("quality 10 clearly smaller", sizes[0] < 0.7 * sizes[1], "%d < %d bytes" % tuple(sizes))


@case("CAP-21")
def cap21(c):
    c.open({"after_capture": "SaveAndCopy", "name_template": "%T a/b:c %y"})
    name = os.path.basename(save_capture(c))
    c.ok("template", name.startswith("Screenshot a-b-c "), name)
    c.open({"after_capture": "SaveAndCopy", "name_template": "Fixed"})
    first = save_capture(c)
    with open(first, "rb") as f:
        data = f.read()
    c.open_overlay()
    c.be.drag(AREA[0], AREA[1], AREA[2] - 100, AREA[3])
    c.wait("second file", lambda: len(c.files()) == 2)
    c.eq("files", c.files(), ["Fixed (2).png", "Fixed.png"])
    with open(first, "rb") as f:
        c.ok("first unchanged", f.read() == data)


@case("CAP-24")
def cap24(c):
    c.open({"after_capture": "SaveAndCopy", "copy_path": True})
    save_capture(c)
    c.wait("clipboard", c.clip_is_image)
    types = c.be.clip_types()
    c.ok("picture wins", not any(t.startswith("text/") for t in types), "image/png, no text type")
    c.open({"after_capture": "SaveAndCopy", "copy_path": True, "copy_image": False})
    path = save_capture(c)
    c.wait("clipboard", lambda: c.clip_kind() != "marker")
    c.eq("path as text", c.be.clip_text(), path)


def windows_not_in_picture(c, clean, label):
    c.open_overlay()
    c.be.key("Return")
    c.wait("picture on the clipboard", c.clip_is_image)
    c.wait("overlay closed", lambda: not c.overlay(), 8)
    off = images.differing(c.clip(), clean, (0, 100, W, H - 100))
    c.ok("%s: no DyoSnap window in the picture" % label, off < 1500, "%d pixels differ from the bare screen" % off)


@case("CAP-26")
def cap26(c):
    c.open()
    clean = c.screen()
    c.capture()
    c.be.key("Control", ",")
    c.until(lambda: settings_window(c), 1.5)
    c.settle()
    c.shot("editor and settings open")
    c.set_marker()
    windows_not_in_picture(c, clean, "editor mode")
    c.wait_window()
    c.eq("afterwards windows", len(c.windows()), 1)
    c.shot("only the editor")
    c.open({"after_capture": "CopyOnly"})
    clean = c.screen()
    c.home()
    c.be.key("Control", ",")
    c.until(lambda: settings_window(c), 1.5)
    c.settle()
    c.set_marker()
    windows_not_in_picture(c, clean, "copy mode")
    stays_closed(c, 1.5, "copy mode: nothing opens")


@case("CAP-27")
def cap27(c):
    c.open({"after_capture": "SaveAndCopy"})
    os.rmdir(c.env.save)
    path = save_capture(c)
    c.ok("folder made again with the file", os.path.isfile(path), os.path.basename(path))


@case("CAP-28")
def cap28(c):
    c.open({"after_capture": "SaveAndCopy"})
    c.watch_notifications()
    os.chmod(c.env.save, 0o500)
    try:
        c.open_overlay()
        c.be.drag(*AREA)
        c.wait("picture on the clipboard", c.clip_is_image)
        time.sleep(2)
        c.shot("read only save folder")
        c.eq("files", c.files(), [])
        c.ok("no Saved notification", not any("Saved" in n for n in c.notify_calls()))
        size_ok(c, c.clip(), label="clipboard holds the picture")
        c.ok("still running", c.running())
    finally:
        os.chmod(c.env.save, 0o755)
    c.eyes("note whether any error is visible")


@case("CAP-33")
def cap33(c):
    c.open({"delay_secs": 3}, scene=("--moving",))
    c.start_recording()
    for key, wait in (("c", 2), ("f", 2), ("t", 5)):
        c.be.key("Super", "Shift", key)
        time.sleep(wait)
        c.ok("Super+Shift+%s does nothing" % key.upper(),
             not c.overlay() and c.clip_kind() == "marker" and c.recording())
    c.be.tray_click("Cancel")
    c.wait("recorder gone", lambda: not c.recording())
