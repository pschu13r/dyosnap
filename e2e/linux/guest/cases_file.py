"""FILE: open, save and files."""
import hashlib
import os
import re
import shutil
import time

import images
import ui
from backend import run
from framework import AREA, BLUE, GREEN, GREY, SAND, SNAP_NAME, Stop, case


def sha(path):
    with open(path, "rb") as f:
        return hashlib.sha1(f.read()).hexdigest()


def kind(path):
    with open(path, "rb") as f:
        head = f.read(8)
    if head.startswith(b"\x89PNG"):
        return "PNG"
    return "JPEG" if head.startswith(b"\xff\xd8\xff") else "?"


def put(c, name, folder=None, source="test.png"):
    path = os.path.join(folder or c.env.save, name)
    shutil.copy(os.path.join(c.env.files, source), path)
    return path


def draw(c, ed, a=(60, 60), b=(300, 60)):
    c.be.key("l")
    return ed.draw(a, b)


def save(c, timeout=12):
    c.be.key("Control", "s")
    c.no_window(timeout)


def open_file(c, path, colour=SAND):
    """Open a file as "Open With" does: run dyosnap with it."""
    had = c.windows()
    c.second(path)
    if had:  # a window of an earlier picture would be taken for the new one
        time.sleep(1)
    return c.window_editor(colour, "editor with %s" % os.path.basename(path))


def start_with_dialog(c):
    """Start "Open Picture…" from the home window and return the file chooser."""
    win = c.home()
    c.be.click(*ui.at(c.be.name, win, *ui.HOME["open_picture"]))
    return c.dialog()


def open_picture(c, path, colour):
    start_with_dialog(c)
    c.dialog_enter(path)
    return c.window_editor(colour, "editor with %s" % os.path.basename(path))


@case("FILE-01")
def file01(c):
    c.open()
    c.watch_notifications()
    ed = c.editor()
    c.be.move(*ed.pos("save"))
    time.sleep(1.5)  # a tooltip comes after a delay
    c.shot("tooltip of Save")
    ed.click("save")
    path = c.wait_file(c.env.save)
    c.saved_notification(path)
    c.no_window(5)
    c.ok("editor closed", True)
    name = os.path.basename(path)
    c.ok("file", re.fullmatch(SNAP_NAME + r"\.png", name) is not None and kind(path) == "PNG", name)
    c.shot("after Save")


@case("FILE-02")
def file02(c):
    source = os.path.join(c.env.files, "test.png")
    before = sha(source)
    c.open()
    ed = open_picture(c, source, SAND)
    draw(c, ed, (100, 500), (600, 500))
    ed.park()
    c.shot("opened and drawn on")
    save(c)
    c.ok("original unchanged", sha(source) == before)
    c.eq("save folder", c.files(), ["test.png"])
    img = images.load(os.path.join(c.env.save, "test.png"))
    c.ok("new file has the drawing", images.red(img) > 500, "%d red px" % images.red(img))


@case("FILE-03")
def file03(c):
    c.open()
    path = put(c, "a.png")
    before = sha(path)
    ed = open_file(c, path)
    draw(c, ed, (100, 500), (600, 500))
    save(c)
    c.eq("files", c.files(), ["a.png"])
    c.ok("overwritten with the drawing", sha(path) != before and images.red(images.load(path)) > 500)


@case("FILE-04")
def file04(c):
    c.open()
    first = put(c, "a.png", source="other.png")
    before = sha(first)
    outside = os.path.join(c.env.files, "a.png")
    shutil.copy(os.path.join(c.env.files, "test.png"), outside)
    for _ in range(2):
        open_file(c, outside)
        save(c)
    c.eq("files", c.files(), ["a (2).png", "a (3).png", "a.png"])
    c.ok("a.png unchanged", sha(first) == before)
    os.unlink(outside)


def rename(c, ed, name, select_all=True):
    ed.click("name")
    time.sleep(0.4)
    if select_all:
        c.be.key("Control", "a")
    c.be.type(name)
    c.be.key("Return")
    time.sleep(0.6)


@case("FILE-05")
def file05(c):
    c.open()
    ed = c.editor()
    rename(c, ed, "report")
    c.ok("Enter only ends the field", len(c.windows()) == 1 and c.files() == [])
    c.shot("name typed")
    save(c)
    c.eq("save folder", c.files(), ["report.png"])


@case("FILE-06")
def file06(c):
    c.open()
    ed = c.editor()
    rename(c, ed, "a/b:c")
    save(c)
    c.eq("first", c.files(), ["a-b-c.png"])
    ed = c.editor()
    rename(c, ed, "   ")
    save(c)
    new = [n for n in c.files() if n != "a-b-c.png"]
    c.ok("spaces only get a Snap name", len(new) == 1 and re.fullmatch(SNAP_NAME + r"\.png", new[0]) is not None,
         ", ".join(new))


@case("FILE-07")
def file07(c):
    c.open()
    path = put(c, "old.png")
    before = sha(path)
    ed = open_file(c, path)
    ed.click("name")
    time.sleep(0.4)
    c.be.key("Control", "a")
    c.be.type("new")
    c.be.key("Return")
    time.sleep(0.6)
    save(c)
    c.eq("files", c.files(), ["new.png", "old.png"])
    c.ok("old file stays unchanged", sha(path) == before)


@case("FILE-08")
def file08(c):
    c.open()
    ed = c.editor()
    ed.click("chip")
    ed.park()
    c.settle()
    c.shot("after clicking the chip")
    save(c)
    names = c.files()
    c.ok("file ends in .jpg and is JPEG", len(names) == 1 and names[0].endswith(".jpg")
         and kind(os.path.join(c.env.save, names[0])) == "JPEG", ", ".join(names))
    c.eq("setting", c.settings().get("format"), "Jpg")
    c.eyes("the chip reads JPG")


def save_as(c, ed, path):
    ed.menu("save_as")
    c.dialog()
    c.shot("save dialog")
    c.dialog_enter(path, save=True)


@case("FILE-09")
def file09(c):
    target = os.path.join(c.env.files, "saved-as.png")
    if os.path.exists(target):
        os.unlink(target)
    c.open()
    ed = c.editor()
    save_as(c, ed, target)
    c.wait("the file", lambda: os.path.isfile(target), 10)
    c.no_window()
    c.ok("written there, editor closed", kind(target) == "PNG", "saved-as.png")
    c.eq("save folder", c.files(), [])
    os.unlink(target)
    c.eyes("the dialog starts in the save folder with '<name>.png' filled in")


@case("FILE-10")
def file10(c):
    target = os.path.join(c.env.files, "real.jpg")
    for old in (target, target + ".png"):
        if os.path.exists(old):
            os.unlink(old)
    c.open()
    ed = c.editor()
    try:
        save_as(c, ed, target)
        c.wait("the file", lambda: os.path.isfile(target) and os.path.getsize(target) > 0, 10)
        time.sleep(0.5)
        c.eq("content of .jpg", kind(target), "JPEG")
        os.unlink(target)
    finally:
        if c.be.name == "kde":  # the unticked "Automatically select filename extension"
            run(["kwriteconfig6", "--file", "kdeglobals", "--group", "KFileDialog Settings", "--key",
                 "Automatically select filename extension", "--delete"], env=dict(os.environ, **c.be.app_env()))


@case("FILE-11")
def file11(c):
    c.open()
    ed = c.editor()
    draw(c, ed)
    kept = c.clip_hash()
    ed.park()
    plain = c.settle().crop(ed.picture_area())
    ed.menu("save_as")
    c.dialog()
    c.be.key("Escape")
    time.sleep(1.5)
    ed.park()
    c.eq("save folder", c.files(), [])
    c.ok("editor open with all shapes", len(c.windows()) == 1
         and images.differing(plain, c.settle().crop(ed.picture_area())) == 0 and c.clip_hash() == kept)


@case("FILE-12")
def file12(c):
    c.open()
    ed = c.editor()
    os.chmod(c.env.save, 0o500)
    try:
        c.be.key("Control", "s")
        time.sleep(2)
        ed.park()
        c.shot("save into a read only folder")
        c.ok("editor stays open", len(c.windows()) == 1)
        c.eq("files", c.files(), [])
    finally:
        os.chmod(c.env.save, 0o755)
    c.eyes("message 'Could not save: …'")


@case("FILE-13")
def file13(c):
    c.open()
    ed = c.editor()
    red = images.red(draw(c, ed))
    c.be.key("Control", "w")
    c.no_window(5)
    c.ok("no question, no window", True)
    c.eq("save folder", c.files(), [])
    c.set_marker()
    c.be.key("Super", "Shift", "e")
    ed = c.window_editor(BLUE, "Open Latest Image")
    img = c.shot("reopened").crop(ed.pic)
    now = images.red(img)
    c.ok("drawing is back", now > 0.7 * red, "%d red px, drawn %d" % (now, red))


@case("FILE-15")
def file15(c):
    c.open()
    path = put(c, "a.png")
    ed = open_file(c, path)
    ed.menu("copy_path", saved=True)
    c.wait("path on the clipboard", lambda: c.be.clip_text() != c.marker, 5)
    c.shot("after Copy File Path")
    c.eq("pasted text", c.be.clip_text(), path)
    c.eyes("message 'Copied the file path'")


@case("FILE-17")
def file17(c):
    c.open()
    for name, colour, size, stem in (("photo.jpg", GREY, "600 × 400", "photo"), ("test.png", SAND, "800 × 600", "test")):
        ed = open_picture(c, os.path.join(c.env.files, name), colour)
        ed.park()
        img = c.shot(name)
        box = images.bbox(img, colour, ed.picture_area(), tol=8)
        c.note("%s opens, shown %dx%d" % (name, box[2] - box[0], box[3] - box[1]))
        c.be.key("Control", "w")
        c.no_window()
    c.eq("clipboard", c.clip_kind(), "marker")
    c.eyes("name is the file stem, status line shows 600 × 400 / 800 × 600 and 'Not on the clipboard'")


@case("FILE-18")
def file18(c):
    c.open()
    start_with_dialog(c)
    c.be.key("Escape")
    time.sleep(1.5)
    home = c.windows()
    c.ok("only the home window is left", len(home) == 1 and home[0]["w"] == 980, "%d windows" % len(home))
    c.be.key("Control", "w")
    c.no_window()
    c.be.tray_click("Open…")
    c.dialog()
    c.be.key("Escape")
    time.sleep(2)
    c.ok("without a window before: none appears", not c.windows(), "%d windows" % len(c.windows()))
    c.ok("still running", c.running())


@case("FILE-19")
def file19(c):
    c.open()
    c.second(os.path.join(c.env.files, "x.png"))
    time.sleep(3)
    c.shot("a text file named x.png")
    c.ok("still running", c.running())
    c.eyes("message starting 'Could not open the picture:'")


def clipboard_picture(c):
    with open(os.path.join(c.env.files, "other.png"), "rb") as f:
        c.be.clip_set(f.read(), "image/png")
    time.sleep(0.8)


@case("FILE-20")
def file20(c):
    c.open()
    clipboard_picture(c)
    c.be.tray_click("Open from Clipboard")
    ed = c.window_editor(GREEN, "editor with the clipboard picture")
    ed.park()
    img = c.shot("opened from the clipboard")
    box = images.bbox(img, GREEN, ed.picture_area(), tol=8)
    c.eq("picture from the other program", "%dx%d" % (box[2] - box[0], box[3] - box[1]), "640x480")
    c.eyes("name from the template, status 'On the clipboard'")


@case("FILE-21")
def file21(c):
    c.open()
    c.be.tray_click("Open from Clipboard")
    time.sleep(2.5)
    c.shot("open from clipboard with text")
    c.ok("no editor", not any(w["w"] == 772 for w in c.windows()))
    c.eq("clipboard", c.clip_kind(), "marker")
    c.eyes("message 'There is no picture on the clipboard'")


@case("FILE-22")
def file22(c):
    c.open()
    c.be.tray_click("Open Latest Image")
    time.sleep(2.5)
    c.shot("nothing taken yet")
    c.ok("still running", c.running())
    put(c, "only.png", source="other.png")
    c.be.tray_click("Open Latest Image")
    ed = c.window_editor(GREEN, "editor with the newest PNG")
    ed.park()
    c.shot("newest PNG")
    c.ok("then the PNG from the save folder opens", ed.pic is not None)
    c.eyes("first picture shows 'No screenshot taken yet', second names it 'only'")


@case("FILE-23")
def file23(c):
    c.open()
    open_file(c, os.path.join(c.env.files, "test.png"))
    c.shot("PNG")
    c.second(os.path.join(c.env.files, "clip.mp4"))
    c.wait("video window", lambda: c.app_window() and c.is_video_window(c.app_window()), 15)
    c.video_ready(2)
    c.shot("MP4")
    n = len(os.popen("pgrep -x dyosnap").read().split())
    c.eq("processes", n, 1)
    c.eyes("'Open With' of the file manager was not used (dyosnap was started with the file); "
           "pictures show test.png and clip.mp4")


@case("FILE-24")
def file24(c):
    c.reset()
    c.scene()
    c.launch(os.path.join(c.env.files, "test.png"), background=False)
    ed = c.window_editor(SAND)
    ed.park()
    c.shot("started with a file")
    box = ed.pic
    c.eq("editor shows test.png", "%dx%d" % (box[2] - box[0], box[3] - box[1]), "800x600")


@case("FILE-27")
def file27(c):
    c.open()
    ed = c.editor()
    save(c)
    for name in c.files():
        os.unlink(os.path.join(c.env.save, name))
    c.be.key("Super", "Shift", "e")
    c.window_editor(BLUE, "Open Latest Image")
    c.shot("picture is back")
    save(c)
    names = c.files()
    c.ok("Save writes a new file", len(names) == 1, ", ".join(names))


@case("FILE-28")
def file28(c):
    c.open()
    ed = c.editor()
    ed.park()
    c.shot("editor")
    size = c.clip().size
    save(c)
    saved = images.load(os.path.join(c.env.save, c.files()[0])).size
    c.eq("file size", "%dx%d" % saved, "%dx%d" % size)
    c.eyes("status line in the first picture shows %d × %d" % saved)


@case("FILE-29")
def file29(c):
    c.open({"copy_path": True, "copy_image": True})
    ed = c.editor()
    c.set_marker()
    ed.click("copy")
    c.wait("clipboard", lambda: c.clip_is_image(), 8)
    time.sleep(1)
    c.ok("a file is saved", len(c.files()) == 1, ", ".join(c.files()))
    types = c.be.clip_types()
    c.ok("clipboard holds the picture only", "image/png" in types and not any(t.startswith("text/") for t in types))


@case("FILE-30")
def file30(c):
    c.open({"copy_path": True, "copy_image": False})
    ed = c.editor()
    c.set_marker()
    ed.click("copy")
    c.no_window()
    c.wait("path on the clipboard", lambda: c.be.clip_text() not in ("", c.marker), 8)
    names = c.files()
    c.ok("a file is saved, editor closed", len(names) == 1, ", ".join(names))
    c.eq("pasted text", c.be.clip_text(), os.path.join(c.env.save, names[0]))


@case("FILE-31")
def file31(c):
    c.open({"copy_path": False, "copy_image": False})
    ed = c.editor()
    c.set_marker()
    ed.click("copy")
    time.sleep(2)
    c.shot("after Copy")
    c.ok("editor stays open", len(c.windows()) == 1)
    c.eq("clipboard", c.clip_kind(), "marker")
    c.eyes("message 'Could not copy the picture', status 'Not on the clipboard'")
