"""FILE: opening, saving and files. Test files are in $HOME/dyosnap-e2e/files (common.py)."""
import os
import time

import common
import images
import ui
from cases_edit import draw_line, line_shown, red_near, stable_clip
from framework import AREA, FILES, GREEN, SAND, SAVE, SNAP_NAME, Stop, case

SNAP_FILE = SNAP_NAME + r"\.png"
GREY = (110, 110, 110)


def start(c, settings=None):
    """App, a capture of the sand area and its editor."""
    c.open(settings)
    return c.editor()


def closed(c, label="the editor closes"):
    c.no_window(15)
    c.ok(label, True)


def app_stays_without_window(c, label="no window", seconds=4):
    time.sleep(seconds)
    return c.ok(label, not c.app_windows(), "%d windows" % len(c.app_windows()))


def open_dialog(c, path):
    """"Open Picture…" of the menu bar menu."""
    common.tray(c, "open_picture")
    common.panel_open(c, path)


def rename(c, ed, name):
    ed.click("name")
    time.sleep(1.5)
    c.input("key", "cmd+a", "type", name, "wait", 0.5, "key", "return")
    time.sleep(1.5)


@case("FILE-01")
def file01(c):
    ed = start(c)
    x, y = ed.pos("save")
    c.move(x, y)
    time.sleep(2.5)
    c.shot("tooltip of Save")
    c.click(x, y)
    closed(c)
    path = c.wait_file(SAVE, SNAP_FILE)
    c.note("file " + path.rsplit("/", 1)[-1])
    c.eq("file size", c.pixel_size(path), "1001x521")
    time.sleep(1)
    c.shot("after Save")
    c.eyes("tooltip with the folder and ⌘S; notification 'Saved' with the path (only if the VM allows "
           "DyoSnap notifications)")


@case("FILE-02", timeout=300)
def file02(c):
    c.open()
    source = common.test_file("test.png")
    before = c.checksum(source)
    open_dialog(c, source)
    ed = c.window_editor(SAND, "editor with test.png")
    draw_line(c, ed)
    c.key("cmd+s")
    path = c.wait_file(SAVE, r"test\.png")
    c.ok("same name in the save folder", c.files() == ["test.png"])
    c.eq("original unchanged", c.checksum(source), before)
    c.ok("the new file holds the drawing", images.red(c.picture(path)) > 500)


@case("FILE-03", timeout=300)
def file03(c):
    c.open()
    c.vm.sh('cp "$G/files/test.png" "%s/test.png"' % SAVE)
    before = c.checksum(SAVE + "/test.png")
    ed = common.open_picture(c, SAVE + "/test.png", SAND)
    draw_line(c, ed)
    c.key("cmd+s")
    closed(c)
    c.wait("file written", lambda: c.checksum(SAVE + "/test.png") != before, 15)
    c.eq("files", c.files(), ["test.png"])
    c.ok("the file is overwritten", images.red(c.picture(SAVE + "/test.png")) > 500)


@case("FILE-04", timeout=300)
def file04(c):
    c.open()
    c.vm.sh('cp "$G/files/other.png" "%s/a.png"; mkdir -p "$G/files/a"; cp "$G/files/test.png" "$G/files/a/a.png"'
            % SAVE)
    before = c.checksum(SAVE + "/a.png")
    for n in (2, 3):
        common.open_picture(c, common.test_file("a/a.png"), SAND)
        c.key("cmd+s")
        closed(c, "save %d closes the editor" % (n - 1))
        c.wait_file(SAVE, r"a \(%d\)\.png" % n)
    c.eq("files", c.files(), ["a (2).png", "a (3).png", "a.png"])
    c.eq("a.png unchanged", c.checksum(SAVE + "/a.png"), before)


@case("FILE-05")
def file05(c):
    ed = start(c)
    rename(c, ed, "report")
    c.ok("Enter only ends the name field", c.app_window() is not None and c.files() == [])
    c.key("cmd+s")
    c.wait_file(SAVE, r"report\.png")
    c.eq("files", c.files(), ["report.png"])


@case("FILE-06", timeout=300)
def file06(c):
    ed = start(c)
    rename(c, ed, "a/b:c")
    c.key("cmd+s")
    closed(c, "first save")
    c.wait_file(SAVE, r"a-b-c\.png")
    c.ok("a/b:c is saved as a-b-c.png", c.files() == ["a-b-c.png"], str(c.files()))
    c.set_marker()
    ed = c.editor()
    rename(c, ed, "   ")
    c.key("cmd+s")
    closed(c, "second save")
    name = c.wait_file(SAVE, SNAP_FILE).rsplit("/", 1)[-1]
    c.ok("only spaces gives a Snap name", len(c.files()) == 2, name)


@case("FILE-07", timeout=300)
def file07(c):
    c.open()
    c.vm.sh('cp "$G/files/test.png" "%s/old.png"' % SAVE)
    before = c.checksum(SAVE + "/old.png")
    ed = common.open_picture(c, SAVE + "/old.png", SAND)
    rename(c, ed, "renamed")
    c.key("cmd+s")
    closed(c)
    c.wait_file(SAVE, r"renamed\.png")
    c.eq("files", c.files(), ["old.png", "renamed.png"])
    c.eq("old file unchanged", c.checksum(SAVE + "/old.png"), before)


@case("FILE-08", timeout=300)
def file08(c):
    ed = start(c)
    ed.click("chip")
    time.sleep(2)
    ed.park()
    c.shot("after clicking the chip")
    c.wait("format in the settings", lambda: c.settings().get("format") == "Jpg", 10)
    c.ok("settings say JPEG", True)
    ed.click("save")
    closed(c)
    path = c.wait_file(SAVE, SNAP_NAME + r"\.jpg")
    c.ok("file is a JPEG", c.file_type(path).startswith("JPEG"), c.file_type(path).split(",")[0])
    c.eyes("the chip says JPG")


@case("FILE-09", timeout=360)
def file09(c):
    ed = start(c)
    c.vm.sh('mkdir -p "$G/files/out"; rm -f "${G:?}"/files/out/*.png')
    ed.menu("save_as")
    common.wait_panel(c, "save dialog")
    c.shot("save dialog")
    common.panel_save(c, "chosen", FILES + "/out")
    c.wait_file(FILES + "/out", r"chosen\.png")
    c.eq("written to the chosen folder", c.files(FILES + "/out"), ["chosen.png"])
    closed(c)
    c.eq("save folder", c.files(), [])
    c.eyes("the dialog starts in the save folder (DyoSnap) with '<name>.png' filled in")


@case("FILE-10", timeout=300)
def file10(c):
    ed = start(c)
    ed.menu("save_as")
    common.wait_panel(c, "save dialog")
    # The dialog selects the name without ".png", and Cmd+A does nothing in it (no Edit menu):
    # the arrow keys select the whole name.
    c.input("key", "down", "key", "shift+up", "type", "photo.jpg", "wait", 0.5)
    common.panel_save(c)
    path = c.wait_file(SAVE, None)
    c.ok("name kept", c.files() == ["photo.jpg"], str(c.files()))
    c.ok("a real JPEG", c.file_type(path).startswith("JPEG"), c.file_type(path).split(",")[0])


@case("FILE-11", timeout=300)
def file11(c):
    ed = start(c)
    draw_line(c, ed)
    ed.menu("save_as")
    common.wait_panel(c, "save dialog")
    c.key("escape")
    c.wait("dialog closed", lambda: not common.panel(c), 15)
    time.sleep(2)
    c.eq("files", c.files(), [])
    c.ok("editor open with the shape", c.app_window() is not None and line_shown(c, ed))


@case("FILE-12", timeout=300)
def file12(c):
    c.open()
    c.vm.sh('mkdir -p "$G/files/ro"; chmod 500 "$G/files/ro"')
    c.cleanup(lambda: c.vm.sh('chmod 700 "$G/files/ro"'))
    folder = common.guest_path(c, c.vm.sh('printf %s "$G/files/ro"'))
    c.stop_app()
    c.write_settings({"save_dir": folder})
    c.launch()
    ed = c.editor()
    c.key("cmd+s")
    time.sleep(3)
    c.shot("after Command-S")
    c.ok("the editor stays open", c.app_window() is not None)
    c.eq("files in the read only folder", c.files(FILES + "/ro"), [])
    c.eyes("message 'Could not save: …'")


@case("FILE-13")
def file13(c):
    ed = start(c)
    draw_line(c, ed)
    c.key("cmd+w")
    closed(c, "closes without a question")
    c.eq("files", c.files(), [])
    common.tray(c, "latest")
    ed = c.window_editor(SAND, "Open Latest Image")
    c.ok("the drawing is back", line_shown(c, ed))


def saved_file_from_recent(c):
    """A saved screenshot, opened from "Recent" of the start window."""
    c.open({"show_start_window": True})
    c.wait_window("start window")
    c.stop_app()
    c.vm.sh('cp "$G/files/test.png" "%s/recent.png"' % SAVE)
    c.launch()
    win = c.wait_window("start window")
    time.sleep(2)
    c.click(*ui.at(win, *ui.HOME["thumb"]))
    return c.window_editor(SAND, "editor from Recent")


@case("FILE-14", timeout=300)
def file14(c):
    ed = saved_file_from_recent(c)
    c.cleanup(lambda: c.vm.sh("killall Finder; true"))
    finder = lambda: any(w["owner"] == "Finder" and w["layer"] == 0 and w["w"] > 300 for w in c.vm.windows())
    for attempt in (1, 2, 3):  # the VM now and then loses a click on the menu
        ed.menu("show_in_files", saved=True)
        try:
            c.wait("Finder window", finder, 20)
            break
        except Stop:
            if attempt == 3:
                raise
            c.env.log("  note: attempt %d on the menu opened nothing" % attempt)
    time.sleep(2)
    c.ok("a Finder window opens", True)
    c.shot("Finder")
    c.eyes("Finder shows the folder DyoSnap with recent.png selected")


@case("FILE-15", timeout=300)
def file15(c):
    ed = saved_file_from_recent(c)
    ed.menu("copy_path", saved=True)
    full = common.guest_path(c, c.vm.sh('printf %%s "%s/recent.png"' % SAVE))
    c.wait("path on the clipboard", lambda: c.clip_text() == full, 10)
    c.ok("the text is the full path", True)
    c.shot("after Copy File Path")
    c.eyes("message 'Copied the file path'")


@case("FILE-16", timeout=300)
def file16(c):
    ed = start(c)
    draw_line(c, ed)
    ed.menu("open_default")
    c.cleanup(lambda: c.vm.sh("pkill -x Preview; true"))

    def preview():
        return next((w for w in c.vm.windows() if w["owner"] == "Preview" and w["layer"] == 0 and w["w"] > 300), None)

    win = c.wait("Preview window", preview, 25)
    time.sleep(3)
    win = preview() or win
    img = c.shot("Preview")
    n = images.red(img, (win["x"], win["y"] + 60, win["x"] + win["w"], win["y"] + win["h"]))
    c.ok("Preview shows the picture with the shape", n > 300, "%d red points, window '%s'" % (n, win["title"]))
    c.ok("the editor stays open", any(w["layer"] == 0 for w in c.windows()))


@case("FILE-17", timeout=360)
def file17(c):
    c.open()
    for name, colour, size in (("photo.jpg", GREY, (600, 400)), ("test.png", SAND, (792, 600))):
        open_dialog(c, common.test_file(name))
        time.sleep(2)
        ed = c.window_editor(None, "editor with " + name)
        ed.pic = images.bbox(c.screen(), colour, ed.picture_area(), tol=8) or (0, 0, 0, 0)
        shown = (ed.pic[2] - ed.pic[0], ed.pic[3] - ed.pic[1])
        c.ok("%s opens" % name, abs(shown[0] - size[0]) <= 3 and abs(shown[1] - size[1]) <= 3, "%dx%d points" % shown)
        c.eq("clipboard after %s" % name, c.clip_kind(), "marker")
        ed.park()
        c.shot(name)
        c.key("cmd+w")
        c.no_window()
    c.eyes("names 'photo' and 'test', status 'Not on the clipboard' with 600 × 400 and 800 × 600")


@case("FILE-18")
def file18(c):
    c.open()
    common.tray(c, "open_picture")
    common.wait_panel(c, "open dialog")
    c.key("escape")
    c.wait("dialog closed", lambda: not common.panel(c), 15)
    app_stays_without_window(c, "no window appears")
    c.ok("app still runs", c.running())


@case("FILE-19")
def file19(c):
    c.open()
    c.open_file(common.test_file("x.png"))
    c.wait_window("message window")
    time.sleep(1)
    c.shot("after opening x.png")
    c.ok("a window shows", c.app_window() is not None)
    c.eyes("message starting 'Could not open the picture:'")


@case("FILE-20")
def file20(c):
    c.open()
    c.set_clip_image(common.test_file("other.png"))
    common.tray(c, "clipboard")
    ed = c.window_editor(GREEN, "Open from Clipboard")
    shown = (ed.pic[2] - ed.pic[0], ed.pic[3] - ed.pic[1])
    c.ok("opens with that picture", abs(shown[0] - 640) <= 3 and abs(shown[1] - 480) <= 3, "%dx%d points" % shown)
    ed.park()
    c.shot("from the clipboard")
    c.eyes("name from the template (Snap <date> <time>), status 'On the clipboard' with 640 × 480")


@case("FILE-21")
def file21(c):
    c.open()
    c.set_clip_text("just text")
    common.tray(c, "clipboard")
    c.wait_window("message window")
    time.sleep(1)
    c.shot("Open from Clipboard with text")
    c.ok("a window shows", c.app_window() is not None)
    c.eyes("message 'There is no picture on the clipboard'")


@case("FILE-22", timeout=300)
def file22(c):
    c.open()  # reset removed latest-capture.png, latest-edit.json and .png; the save folder is empty
    common.tray(c, "latest")
    c.wait_window("message window")
    time.sleep(1)
    c.shot("empty save folder")
    c.key("cmd+w")
    c.no_window()
    c.vm.sh('cp "$G/files/other.png" "%s/newest.png"' % SAVE)
    common.tray(c, "latest")
    time.sleep(2)
    ed = c.window_editor(GREEN, "newest PNG")
    shown = ed.pic[2] - ed.pic[0]
    c.ok("then the newest PNG of the save folder opens", abs(shown - 640) <= 3, "%d points wide" % shown)
    c.shot("with one PNG")
    c.eyes("first the message 'No screenshot taken yet'")


@case("FILE-23", timeout=300)
def file23(c):
    c.open()
    ed = common.open_picture(c, "test.png", SAND)
    c.ok("PNG in the editor", not c.is_video_window(ed.win))
    c.shot("PNG")
    c.open_file(common.test_file("clip.mp4"))
    c.wait("video window", lambda: (lambda w: w and c.is_video_window(w))(c.app_window()), 30)
    c.ok("MP4 in the video window", True)
    c.shot("MP4")
    c.eq("DyoSnap processes", len(c.vm.sh("pgrep -x dyosnap; true").split()), 1)


@case("FILE-24")
def file24(c):
    c.reset()
    c.open_file(common.test_file("test.png"))
    ed = c.window_editor(SAND, "editor with test.png")
    c.ok("starts and shows test.png", abs((ed.pic[2] - ed.pic[0]) - 792) <= 3 and c.running(),
         "%d points wide" % (ed.pic[2] - ed.pic[0]))


@case("FILE-27", timeout=300)
def file27(c):
    ed = start(c)
    c.key("cmd+s")
    closed(c, "saved")
    path = c.wait_file(SAVE, SNAP_FILE)
    c.vm.sh('rm -f "%s"' % path)
    c.eq("file deleted", c.files(), [])
    common.tray(c, "latest")
    ed = c.window_editor(SAND, "Open Latest Image")
    c.ok("the picture returns", True)
    c.key("cmd+s")
    closed(c)
    again = c.wait_file(SAVE, None)
    c.ok("Save writes a new file again", len(c.files()) == 1, again.rsplit("/", 1)[-1])


@case("FILE-28", timeout=300)
def file28(c):
    ed = start(c)
    first = (ed.pic[2] - ed.pic[0], ed.pic[3] - ed.pic[1])
    c.key("cmd+s")
    closed(c, "saved")
    path = c.wait_file(SAVE, SNAP_FILE)
    dpi = c.vm.sh('sips -g dpiWidth "%s" | tail -1' % path).split()[-1]
    c.eq("dpi", float(dpi), 144.0)
    c.eq("pixel width", c.pixel_size(path).split("x")[0], "1001")
    ed = common.open_picture(c, path, SAND)
    again = (ed.pic[2] - ed.pic[0], ed.pic[3] - ed.pic[1])
    c.ok("same size on screen", all(abs(again[i] - first[i]) <= 2 for i in (0, 1)), "%dx%d points" % again)


@case("FILE-29", timeout=300)
def file29(c):
    ed = start(c, {"copy_path": True, "copy_image": True})
    c.set_marker()
    ed.click("copy")
    path = c.wait_file(SAVE, SNAP_FILE)
    full = common.guest_path(c, path)
    c.wait("path on the clipboard", lambda: c.clip_text() == full, 10)
    c.ok("a file is saved, its path is the text", True)
    c.ok("an image app gets the picture", c.clip_is_image())


@case("FILE-30", timeout=300)
def file30(c):
    c.open({"copy_path": True, "copy_image": False})
    c.open_overlay()  # not c.editor(): no picture goes to the clipboard with these settings
    c.drag_overlay(*AREA)
    ed = ui.Editor(c, c.wait_window(), SAND)
    c.set_marker()
    ed.click("copy")
    path = c.wait_file(SAVE, SNAP_FILE)
    full = common.guest_path(c, path)
    c.wait("path on the clipboard", lambda: c.clip_text() == full, 10)
    c.ok("a file is saved, its path is the text", True)
    c.ok("no picture on the clipboard", not c.clip_is_image())
    closed(c)


@case("FILE-31", timeout=300)
def file31(c):
    c.open({"copy_path": False, "copy_image": False})
    c.open_overlay()
    c.drag_overlay(260, 540, 760, 800)
    ed = ui.Editor(c, c.wait_window(), SAND)
    ed.click("copy")
    time.sleep(3)
    ed.park()
    c.shot("after Copy")
    c.ok("the editor stays open", c.app_window() is not None)
    c.eq("clipboard", c.clip_kind(), "marker")
    c.eq("files", c.files(), [])
    c.eyes("message 'Could not copy the picture', status 'Not on the clipboard'")
