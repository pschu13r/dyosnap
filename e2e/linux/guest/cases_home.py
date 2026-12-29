"""HOME: the start window."""
import json
import os
import shutil
import time

import images
import ui
from backend import run
from common import (close_others, fake_opener, home_click, home_window, open_home, open_settings,
                    others, park, point, settings_window, video_window)
from framework import AREA, BLUE, GREEN, GREY, H, SAND, Stop, W, case

MAGENTA, CYAN, ORANGE, PURPLE = (200, 30, 160), (20, 190, 200), (240, 130, 20), (110, 50, 190)


def solid(c, path, colour, age):
    """A picture of one colour, `age` seconds old."""
    from PIL import Image
    Image.new("RGB", (400, 300), colour).save(path)
    old(path, age)


def old(path, age):
    stamp = time.time() - age
    os.utime(path, (stamp, stamp))


def video(c, path, age):
    shutil.copy(os.path.join(c.env.files, "clip.mp4"), path)
    old(path, age)


def thumb_colour(c, i, win=None):
    win = win or home_window(c)
    x, y = point(c, win, *ui.THUMBS[i])
    return images.pixel(c.screen(), x, y)


def near(a, b):
    return all(abs(x - y) < 25 for x, y in zip(a, b))


def has_thumb(c, win, i):
    """A thumbnail sits there: not the plain background of the window."""
    img = c.screen()
    background = images.pixel(img, *point(c, win, 960, 420))
    x, y = ui.THUMBS[i]
    return any(not near(images.pixel(img, *point(c, win, x + dx, y)), background) for dx in (0, 100, 200))  # inside the thumbnail's width


def menu_row(c, row):
    win = home_window(c) or c.home()
    c.act(lambda: home_click(c, "more", win), 0.8, win)
    c.be.click(ui.at(c.be.name, win, *ui.HOME["more"])[0] - 90, win["y"] + ui.TITLE[c.be.name] + ui.HOME_MORE[row])


def editor_after(c, colour=None):
    """The editor that opens after a click in the home window."""
    c.wait("editor", lambda: not c.overlay() and any(w["w"] != 980 and 400 < w["w"] < W for w in c.windows()), 15)
    return c.window_editor(colour)


def tile(c, name):
    """Click a tile of the home window; the window has to close first."""
    win = open_home(c)
    home_click(c, name, win)


@case("HOME-01")
def home01(c):
    c.reset()
    os.unlink(os.path.join(c.env.config, "settings.json"))
    c.scene()
    c.launch(background=False)
    win = c.wait_window("home window")
    park(c)
    c.shot("first start")
    c.eq("width", win["w"], 980)
    c.eq("default content height", win["h"] - ui.TITLE[c.be.name], 588)
    c.eyes("heading 'Capture something', the line below it, four tiles, 'Timed Capture (5 s)', "
           "'Open Picture…', '…', 'Recent' with 'Open folder', the start checkbox with little space below")


@case("HOME-02")
def home02(c):
    c.keep_desktop()
    c.open()
    open_home(c)
    c.shot("default keys")
    c.be.set_shortcut("full", "<Super><Shift>b")
    time.sleep(2)
    c.shot("after another key for full screen")
    c.eyes("Super+Shift+C, F, W, V and T under the names; then Full Screen shows Super+Shift+B")


@case("HOME-03")
def home03(c):
    c.open()
    tile(c, "tile_area")
    c.wait("overlay", c.overlay)
    c.ok("home window closed first", home_window(c) is None)
    c.settle()
    c.be.drag(*AREA)
    ed = editor_after(c, BLUE)
    c.eq("editor opens with the area", c.clip_kind(), "image 501x241")


@case("HOME-04")
def home04(c):
    c.open()
    tile(c, "tile_full")
    c.wait("picture", c.clip_is_image, 12)
    editor_after(c)
    c.eq("picture", c.clip_kind(), "image %dx%d" % (W, H))
    share = images.share(c.clip(), BLUE, (480, 300, 940, 520))
    c.ok("no DyoSnap window in the picture", share > 0.95, "%.0f %% scene where the window was" % (share * 100))


@case("HOME-05")
def home05(c):
    c.open()
    tile(c, "tile_window")
    if c.be.name == "kde":
        c.wait("overlay", c.overlay)
        c.be.move(600, 300)
        c.settle()
        target = c.scene_window()
        c.be.click(600, 300)
        c.wait("picture", c.clip_is_image, 12)
        c.eq("picture is the window", c.clip_kind(), "image %dx%d" % (target["w"], target["h"]))
    else:
        c.window_picker()
        # The picker starts with an area; W is its window mode.
        c.act(lambda: c.be.key("w"), 1.5)
        c.shot("GNOME picker, window mode")
        c.be.key("Return")
        c.wait("picture", c.clip_is_image, 15)
        c.note("picture %s" % c.clip_kind())
    editor_after(c)
    c.shot("editor")
    c.eyes("the editor shows the chosen window")


@case("HOME-06")
def home06(c):
    c.open()
    tile(c, "tile_record")
    c.wait("overlay", c.overlay)
    c.ok("home window closed", home_window(c) is None)
    c.settle()
    c.shot("record overlay")
    c.be.key("Escape")
    time.sleep(1.5)
    c.ok("Esc: no window stays", not c.windows(), "%d windows" % len(c.windows()))
    c.eyes("the record area with its panel and Record button")


@case("HOME-07")
def home07(c):
    c.open()
    tile(c, "timed")
    start = time.time()
    c.wait("home window closed", lambda: home_window(c) is None, 4)
    c.wait("timed picture", c.clip_is_image, 15)
    took = time.time() - start
    c.ok("taken after about 5 s", 4.5 <= took <= 8.5, "%.1f s" % took)
    editor_after(c)
    c.eq("whole screen", c.clip_kind(), "image %dx%d" % (W, H))


@case("HOME-08")
def home08(c):
    c.open()
    tile(c, "open_picture")
    c.dialog()
    c.shot("file dialog")
    c.dialog_enter(os.path.join(c.env.files, "test.png"))
    ed = editor_after(c, SAND)
    ed.park()
    c.shot("editor")
    c.eq("editor shows test.png", "%dx%d" % (ed.pic[2] - ed.pic[0], ed.pic[3] - ed.pic[1]), "800x600")
    c.eyes("the dialog offers png, jpg, jpeg, mp4, mov; the top bar names test")


@case("HOME-09")
def home09(c):
    c.open()
    win = open_home(c)
    x, y = ui.at(c.be.name, win, *ui.HOME["more"])
    c.be.move(x, y)
    time.sleep(1.5)
    c.shot("tooltip")
    c.act(lambda: c.be.click(x, y), 0.8, win)
    c.shot("menu")
    c.eyes("tooltip 'More'; rows Capture Previous Area, line, Open Picture…, Open from Clipboard, "
           "Open Latest Image, Open Saved Snaps Folder, line, Settings… (Ctrl+,), line, Quit DyoSnap")


@case("HOME-10")
def home10(c):
    c.open()
    c.capture()
    c.be.key("Control", "w")
    c.no_window()
    open_home(c)
    c.set_marker()
    menu_row(c, "previous")
    c.wait("picture", c.clip_is_image, 12)
    editor_after(c, BLUE)
    c.eq("same area without dragging", c.clip_kind(), "image 501x241")


@case("HOME-11")
def home11(c):
    c.open()
    open_home(c)
    menu_row(c, "settings")
    c.wait("settings", lambda: settings_window(c))
    c.settle()
    c.shot("from the menu")
    c.be.key("Control", "w")
    c.wait("settings closed", lambda: not settings_window(c))
    time.sleep(0.8)
    c.be.key("Control", ",")
    c.wait("settings", lambda: settings_window(c))
    c.ok("opens from the menu and with Ctrl+,", True)
    c.eyes("tabs General, Screenshots, Video, About")


@case("HOME-12")
def home12(c):
    c.open()
    open_home(c)
    c.may_quit = True
    menu_row(c, "quit")
    c.wait("DyoSnap gone", lambda: not c.running())
    time.sleep(1.5)
    c.eq("tray icon", c.be.tray_item(), None)
    c.eq("dyosnap processes", run(["pgrep", "-x", "dyosnap"]).stdout.decode().split(), [])
    c.ok("no window left", not c.windows())


@case("HOME-13")
def home13(c):
    c.open()
    win = open_home(c)
    c.shot("empty folders")
    c.ok("no thumbnails", not any(has_thumb(c, win, i) for i in range(3)))
    c.eyes("'Nothing saved yet.' under Recent")


@case("HOME-14")
def home14(c):
    c.open()
    save = c.env.save
    solid(c, os.path.join(save, "a.png"), PURPLE, 500)
    solid(c, os.path.join(save, "b.png"), ORANGE, 400)
    solid(c, os.path.join(save, "c.png"), CYAN, 300)
    video(c, os.path.join(save, "clip.mp4"), 200)
    solid(c, os.path.join(save, "d.png"), MAGENTA, 100)
    win = open_home(c)
    c.until(lambda: near(thumb_colour(c, 0, win), MAGENTA) and near(thumb_colour(c, 2, win), CYAN), 2)
    c.video_ready(2)  # the video's thumbnail is made by ffmpeg
    c.shot("thumbnails")
    c.ok("newest first", near(thumb_colour(c, 0, win), MAGENTA) and near(thumb_colour(c, 2, win), CYAN),
         "first %s third %s" % (images.hexa(thumb_colour(c, 0, win)), images.hexa(thumb_colour(c, 2, win))))
    background = images.pixel(c.screen(), *point(c, win, 960, 420))
    c.ok("three thumbnails", all(has_thumb(c, win, i) for i in range(3)))
    c.eyes("no fourth one, names below; the middle one is the video's first frame with a round play mark")


@case("HOME-15")
def home15(c):
    c.open()
    video(c, os.path.join(c.env.save, "clip.mp4"), 200)
    solid(c, os.path.join(c.env.save, "d.png"), MAGENTA, 100)
    win = open_home(c)
    c.be.click(*point(c, win, *ui.THUMBS[0]))
    ed = editor_after(c, MAGENTA)
    c.ok("picture opens in the editor", ed.pic is not None)
    c.be.key("Control", "w")
    c.no_window()
    win = open_home(c)
    c.video_ready(1.5)
    c.be.click(*point(c, win, *ui.THUMBS[1]))
    video_window(c)
    c.ok("video opens in the video window", True)
    c.shot("video window")


@case("HOME-16")
def home16(c):
    other = os.path.join(c.env.files, "othervideos")
    c.clear_folder(other)
    c.open({"video_dir": other})
    solid(c, os.path.join(c.env.save, "c.png"), CYAN, 300)
    video(c, os.path.join(other, "new.mp4"), 200)
    solid(c, os.path.join(c.env.save, "d.png"), MAGENTA, 400)
    for folder in (other, c.env.save):
        with open(os.path.join(folder, "anim.gif"), "wb") as f:
            from PIL import Image
            Image.new("RGB", (400, 300), ORANGE).save(f, "GIF")
    win = open_home(c)
    c.until(lambda: near(thumb_colour(c, 1, win), CYAN) and near(thumb_colour(c, 2, win), MAGENTA), 2)
    c.video_ready(2)
    c.shot("pictures and the video folder")
    c.ok("sorted by time, no GIF", near(thumb_colour(c, 1, win), CYAN) and near(thumb_colour(c, 2, win), MAGENTA),
         "second %s third %s" % (images.hexa(thumb_colour(c, 1, win)), images.hexa(thumb_colour(c, 2, win))))
    c.eyes("the first thumbnail is new.mp4 from the video folder")


@case("HOME-17")
def home17(c):
    c.open()
    with open(os.path.join(c.env.save, "broken.png"), "w") as f:
        f.write("this is text\n")
    win = open_home(c)
    time.sleep(1.5)
    c.shot("broken thumbnail")
    c.be.click(*point(c, win, *ui.THUMBS[0]))
    time.sleep(2)
    c.shot("after the click")
    c.ok("still running", c.running())
    c.ok("no editor", not any(w["w"] == 772 for w in c.windows()))
    c.eyes("'No preview' in the box; message 'Could not open the picture: …'")


@case("HOME-18")
def home18(c):
    c.open()
    solid(c, os.path.join(c.env.save, "c.png"), CYAN, 300)
    newest = os.path.join(c.env.save, "d.png")
    solid(c, newest, MAGENTA, 100)
    win = open_home(c)
    os.unlink(newest)
    c.be.click(*point(c, win, *ui.THUMBS[0]))
    time.sleep(2)
    c.shot("click on the deleted file")
    c.ok("still running", c.running())
    for _ in range(3):
        if c.windows():
            c.be.key("Control", "w")
            time.sleep(0.8)
    win = open_home(c)
    c.until(lambda: near(thumb_colour(c, 0, win), CYAN), 1.5)
    c.ok("thumbnail gone after reopening", near(thumb_colour(c, 0, win), CYAN) and not has_thumb(c, win, 1))
    c.eyes("message 'Could not open the picture: …' after the click")


@case("HOME-19")
def home19(c):
    c.reset()
    c.cleanup(lambda: close_others(c))
    opened = fake_opener(c, pass_folders=True)
    c.scene()
    c.launch()
    shutil.rmtree(c.env.save)
    for step, how in ((1, "link"), (2, "menu")):
        win = open_home(c)
        if how == "link":
            home_click(c, "open_folder", win)
        else:
            menu_row(c, "folder")
        c.wait("opener asked", lambda: len(opened()) >= step)
        c.wait("file manager window", lambda: others(c), 15)
        time.sleep(1.5)
        c.shot("after the %s" % how)
        close_others(c)
    c.eq("opened both times", opened(), [c.env.save, c.env.save])
    c.ok("missing folder created", os.path.isdir(c.env.save))
    c.eyes("the file manager shows the save folder")


@case("HOME-20")
def home20(c):
    c.open()
    tile(c, "tile_area")
    c.wait("overlay", c.overlay)
    c.settle()
    c.ok("no home window under the overlay", home_window(c) is None)
    c.be.key("Escape")
    time.sleep(2.5)
    c.ok("cancelled, no window comes back", not c.windows(), "%d windows" % len(c.windows()))
    c.eq("clipboard", c.clip_kind(), "marker")


@case("HOME-21")
def home21(c):
    c.open()
    solid(c, os.path.join(c.env.save, "d.png"), MAGENTA, 100)
    win = open_home(c)
    spot = point(c, win, *ui.THUMBS[0])
    c.be.move(*spot)
    time.sleep(1)
    c.shot("hover")
    c.be.click(*spot, button="right")
    time.sleep(1.5)
    c.shot("right click")
    c.ok("nothing opens", len(c.windows()) == 1)
    c.eyes("hover look on the thumbnail; no context menu")


@case("HOME-22", timeout=240)
def home22(c):
    c.keep_desktop()
    c.open()
    shown = lambda: c.settings().get("show_start_window", True)
    win = open_home(c)
    c.shot("fresh")
    for name, want in (("start_label", False), ("start_box", True)):
        home_click(c, name, win)
        c.until(lambda: shown() == want, 1)
        c.eq("%s toggles" % name, shown(), want)
    # Without the pointer: the box is the last thing in the tab order.
    c.be.key("Control", "w")
    c.no_window()
    c.restart()
    win = open_home(c)
    c.act(lambda: c.be.key("Shift", "Tab"), 0.6, win)
    c.shot("focus ring")
    c.be.key("space")
    c.until(lambda: shown() is False, 1)
    c.eq("Space toggles", shown(), False)
    c.be.key("Control", "w")
    c.no_window()
    open_home(c)
    c.eq("state kept", shown(), False)
    c.shot("reopened")
    c.be.set_dark(False)
    time.sleep(1)
    c.shot("light")
    if c.be.name == "gnome":
        c.be.gsettings("set", "org.gnome.shell", "enabled-extensions", "[]")
        time.sleep(1)
        c.be.key("Control", "w")
        c.no_window()
        c.second()
        c.wait("home", lambda: home_window(c))
        park(c)
        c.settle()
        c.shot("with the tray card")
    c.eyes("ticked box below the thumbnails, visible without scrolling; focus ring on it after Shift+Tab; "
           "GNOME: with the tray card it is reached by scrolling")
