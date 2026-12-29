"""LOOK: appearance, window sizes and the keyboard."""
import os
import time

import images
import ui
from common import (close_others, home_window, open_home, open_settings, park, record, settings_window,
                    video_window)
from framework import AREA, BLUE, H, SAND, Stop, W, case


def picture(c, name, size, colour=SAND):
    from PIL import Image
    path = os.path.join(c.env.files, name)
    Image.new("RGB", size, colour).save(path)
    c.cleanup(lambda: os.path.exists(path) and os.unlink(path))
    return path


def level(c, win):
    """Mean brightness of a window's lower part (away from dark previews)."""
    t = ui.TITLE[c.be.name]
    return images.brightness(c.screen(), (win["x"] + 10, win["y"] + t + 8, win["x"] + 200, win["y"] + t + 60))


def look(c, dark):
    """Home, editor, Settings and video window in the desktop's look."""
    c.be.set_dark(dark)
    word = "dark" if dark else "light"
    ok = (lambda v: v < 100) if dark else (lambda v: v > 170)
    open_home(c)
    seen = {"home": level(c, home_window(c))}
    c.shot("%s home" % word)
    s = open_settings(c)
    seen["settings"] = level(c, settings_window(c))
    s.shot("%s settings" % word)
    c.close_windows()
    c.capture()
    seen["editor"] = level(c, c.app_window())
    c.shot("%s editor" % word)
    c.close_windows()
    c.ok("%s: home, editor and Settings" % word, all(ok(v) for v in seen.values()),
         " ".join("%s %.0f" % (k, v) for k, v in seen.items()))
    v = record(c, 2)
    c.ok("%s: the video window is dark" % word, c.is_video_window(v.win))
    c.shot("%s video window" % word)
    c.close_windows()


@case("LOOK-01", timeout=220)
def look01(c):
    c.keep_desktop()
    c.open()
    look(c, False)
    c.eyes("no unreadable text")


@case("LOOK-02", timeout=220)
def look02(c):
    c.keep_desktop()
    c.open()
    look(c, True)
    c.eyes("no unreadable text")


@case("LOOK-03")
def look03(c):
    c.keep_desktop()
    c.open()
    c.be.set_dark(False)
    c.capture()
    c.home()
    open_settings(c)
    for dark in (False, True):
        c.be.set_dark(dark)
        c.until(lambda: (level(c, settings_window(c)) < 100) if dark else (level(c, settings_window(c)) > 170), 1.5)
        c.settle()
        v = level(c, settings_window(c))
        c.ok("Settings follows %s" % ("dark" if dark else "light"), v < 100 if dark else v > 170, "%.0f" % v)
        c.shot("dark" if dark else "light")
    c.eyes("home, editor and Settings change without restart, title bars too")


def corner_drag(c, win, dw, dh):
    x, y = win["x"] + win["w"] + 2, win["y"] + win["h"] + 2
    c.act(lambda: c.be.drag(x, y, max(5, x + dw), max(40, y + dh)), 1.5)
    return c.app_window() or win


@case("LOOK-04")
def look04(c):
    c.open()
    win = c.home()
    small = corner_drag(c, win, -900, -600)
    c.eq("smallest content size", "%dx%d" % (small["w"], small["h"] - ui.TITLE[c.be.name]), "900x440")
    park(c)
    c.shot("smallest")
    c.be.scroll(small["x"] + 450, small["y"] + 250, 10)
    park(c)
    c.shot("smallest, scrolled")
    c.eyes("tiles and buttons do not overlap; the page scrolls")


@case("LOOK-05")
def look05(c):
    c.open()
    path = picture(c, "small.png", (200, 120), BLUE)
    c.second(path)
    ed = c.window_editor(BLUE)
    t = ui.TITLE[c.be.name]
    c.ok("window at least 772x360", ed.win["w"] >= 772 and ed.win["h"] - t >= 360,
         "%dx%d" % (ed.win["w"], ed.win["h"] - t))
    ed.park()
    c.shot("small picture")
    box = ed.pic
    c.eq("shown at real size", "%dx%d" % (box[2] - box[0], box[3] - box[1]), "200x120")
    mid = (box[0] + box[2]) / 2 - (ed.win["x"] + ed.win["w"] / 2)
    c.ok("in the middle", abs(mid) <= 3, "%.0f px off" % mid)
    c.eyes("nothing overlaps")


@case("LOOK-06")
def look06(c):
    c.open()
    for name, size in (("big.png", (3000, 2000)), ("tall.png", (600, 4000))):
        path = picture(c, name, size, BLUE)
        c.second(path)
        ed = c.window_editor(BLUE)
        time.sleep(1)
        ed = c.window_editor(BLUE)
        t = ui.TITLE[c.be.name]
        c.ok("%s window at most 75 %%" % name, ed.win["w"] <= 1440 and ed.win["h"] - t <= 810,
             "%dx%d" % (ed.win["w"], ed.win["h"] - t))
        ed.park()
        c.shot(name)
        box = ed.pic
        ratio = (box[2] - box[0]) / max(1, box[3] - box[1])
        c.ok("%s whole picture" % name, abs(ratio / (size[0] / size[1]) - 1) < 0.03,
             "%dx%d" % (box[2] - box[0], box[3] - box[1]))
        c.close_windows()


@case("LOOK-07")
def look07(c):
    c.open()
    ed = c.editor()
    first = ed.win
    shapes = []

    def measure(label, win):
        e = ui.Editor(c, win, BLUE)
        e.park()
        c.settle()
        e = ui.Editor(c, c.app_window() or win, BLUE)
        box = e.pic
        ratio = (box[2] - box[0]) / max(1, box[3] - box[1])
        off = (box[0] + box[2]) / 2 - (e.win["x"] + e.win["w"] / 2)
        shapes.append(abs(ratio / (501 / 241) - 1) < 0.03 and abs(off) <= 3)
        c.shot(label)
        return e

    bigger = corner_drag(c, first, 300, 200)
    c.ok("resizes larger", bigger["w"] > first["w"] + 200, "%d -> %d" % (first["w"], bigger["w"]))
    measure("larger", bigger)
    smaller = corner_drag(c, bigger, -900, -600)
    c.ok("resizes smaller", smaller["w"] < bigger["w"] - 200, "%dx%d" % (smaller["w"], smaller["h"]))
    measure("smaller", smaller)
    c.act(lambda: c.be.click(smaller["x"] + 100, smaller["y"] + 14, times=2), 1.5)
    big = c.app_window() or c.windows()[0]
    c.ok("maximizes", c.be.maximize_state(big), "%dx%d" % (big["w"], big["h"]))
    measure("maximized", big)
    c.ok("picture keeps its proportions and stays centred", all(shapes), str(shapes))
    c.eyes("the free area has the stage colour; bars and pill stay at the edges")


@case("LOOK-08")
def look08(c):
    c.open()
    ed = c.editor()
    small = corner_drag(c, ed.win, -900, -600)
    ed = ui.Editor(c, small)
    c.note("smallest %dx%d" % (small["w"], small["h"]))
    for name in ("colour", "camera", "more"):
        c.act(lambda: ed.click(name), 1, ed.win)
        c.shot(name)
        c.act(lambda: c.be.key("Escape"), 0.6, ed.win)
    c.ok("editor still open", len(c.windows()) == 1)
    c.eyes("colour popover, New capture menu and '…' menu are fully inside the window")


@case("LOOK-11")
def look11(c):
    c.open()
    c.home()
    c.shot("home")
    c.close_windows()
    c.capture()
    c.shot("editor")
    c.close_windows()
    record(c, 2)
    c.shot("video window")
    c.eyes("normal desktop title bar above the DyoSnap bar, no empty gap for window buttons")


@case("LOOK-15")
def look15(c):
    c.open()
    first = c.capture()
    c.close_windows()
    second = c.capture((100, 200, 1300, 900))
    c.ok("size made for the new screenshot", second["w"] > first["w"] + 100,
         "%dx%d then %dx%d" % (first["w"], first["h"], second["w"], second["h"]))
    c.close_windows()
    c.second(picture(c, "small.png", (200, 120), BLUE))
    third = c.window_editor(BLUE).win
    c.ok("and for the opened picture", third["w"] < second["w"] - 100, "%dx%d" % (third["w"], third["h"]))
    c.ok("on screen", third["x"] >= 0 and third["y"] >= 0 and third["x"] + third["w"] <= W
         and third["y"] + third["h"] <= H)
    c.shot("opened picture")
    c.eyes("the window is focused")


@case("LOOK-16")
def look16(c):
    c.open()
    ed = c.editor()
    ed.park()
    c.settle()
    for i in range(1, 5):
        c.act(lambda: c.be.key("Tab"), 0.5, ed.win)
        c.shot("Tab %d" % i)
    for _ in range(3):
        c.be.key("Shift", "Tab")
    before = c.settle()
    c.act(lambda: c.be.key("space"), 1, ed.win)
    c.shot("Space on the focused button")
    c.ok("the key acts like a click", images.differing(before, c.screen()) > 2000)
    c.act(lambda: c.be.key("Escape"), 0.6, ed.win)
    c.act(lambda: ed.tap(250, 120), 0.6, ed.win)
    ed.park()
    c.shot("after a mouse click")
    c.eyes("the ring moves through the buttons in order, greyed ones skipped, and goes after a click")


@case("LOOK-17")
def look17(c):
    c.open()
    ed = c.editor()
    ed.park()

    def slider():
        """The track of the thickness slider; the knob shows the width."""
        (left, y), (right, _) = ed.pos("slider_left"), ed.pos("slider_right")
        return c.screen().crop((left - 2, y - 4, right + 2, y + 4))

    def press(key):
        c.act(lambda: c.be.key(key), 0.8, ed.win)
        return slider()

    def ring():
        """The strip above the knob, where only the focus ring of the slider draws."""
        (left, y), (right, _) = ed.pos("slider_left"), ed.pos("slider_right")
        return c.screen().crop((left - 4, y - 21, right + 4, y - 13))

    same = lambda a, b: images.differing(a, b) < 4
    plain = ring()
    # Only Tab: arrow keys on other controls move the focus on.
    for i in range(1, 30):
        c.act(lambda: c.be.key("Tab"), 0.5, ed.win)
        if not same(plain, ring()):
            break
    else:
        raise Stop("no Tab stop with a ring on the thickness slider")
    start = slider()
    first = press("Right")
    c.ok("Right moves the knob", not same(start, first))
    c.shot("Right on the slider, Tab stop %d" % i)
    second = press("Right")
    c.ok("a second press moves again", not same(first, second) and not same(start, second))
    c.ok("Left moves one step back", same(press("Left"), first))
    c.ok("and another one", same(press("Left"), start))
    c.eyes("the knob moves in even steps and the ring stays on the slider")


@case("LOOK-18")
def look18(c):
    c.open()
    open_home(c)
    for i in range(1, 4):
        c.act(lambda: c.be.key("Tab"), 0.5)
        c.shot("Tab %d" % i)
    c.be.key("Shift", "Tab")
    c.be.key("Shift", "Tab")
    before = c.settle()
    c.be.key("Return")
    time.sleep(2)
    c.shot("after Enter")
    after = c.screen()
    changed = images.differing(before, after)
    c.ok("Enter activates the first stop", changed > 2000, "%d pixels changed" % changed)
    c.be.key("Escape")
    time.sleep(1.5)
    c.eyes("ring in order on every tile and button, the '…' menu too; the page scrolls to the focused item")


@case("LOOK-19")
def look19(c):
    c.open()
    s = open_settings(c)
    for _ in range(8):
        c.be.key("Tab")
        time.sleep(0.2)
    s.shot("focus on Appearance")
    c.act(lambda: c.be.key("Return"), 0.8, s.win)
    c.shot("list")
    c.be.key("Down")
    c.be.key("Return")
    c.until(lambda: c.settings().get("appearance") == "Light", 1)
    c.eq("chosen with the keyboard", c.settings().get("appearance"), "Light")
    c.act(lambda: c.be.key("Return"), 0.8, s.win)
    c.be.key("Escape")
    time.sleep(0.8)
    c.ok("Esc closes only the list", settings_window(c) is not None)
    s.shot("after Esc")
    c.eyes("all controls are reachable, sliders move with arrow keys")


LONG = "long name " * 15  # 150 characters


@case("LOOK-20")
def look20(c):
    c.open()
    with open(os.path.join(c.env.files, "test.png"), "rb") as f:
        data = f.read()
    path = os.path.join(c.env.save, LONG + ".png")
    with open(path, "wb") as f:
        f.write(data)
    open_home(c)
    time.sleep(1.5)
    c.shot("thumbnail")
    c.close_windows()
    c.second(path)
    c.window_editor(SAND)
    park(c)
    c.shot("editor")
    c.eyes("the name is cut with '…' in both; buttons are not pushed out")


@case("LOOK-21")
def look21(c):
    c.open()
    ed = c.editor()
    c.act(lambda: ed.click("name"), 0.5, ed.win)
    c.be.key("Control", "a")
    c.be.clip_set(b"x" * 300, "text/plain")
    time.sleep(0.6)  # the clipboard's way to the app cannot be read
    c.act(lambda: c.be.key("Control", "v"), 0.8, ed.win)
    c.be.key("Return")
    c.be.key("Control", "s")
    time.sleep(2)
    ed.park()
    c.shot("save with 300 characters")
    c.ok("editor stays open", len(c.windows()) == 1)
    c.eq("files", c.files(), [])
    c.eyes("message 'Could not save: …'")


@case("LOOK-22", timeout=200)
def look22(c):
    deep = os.path.join(c.env.files, "a very long folder name that goes on and on and on",
                        "and another very long folder name below it, still going")
    extra = os.path.join(c.env.files, "extra folder with a very long name, much longer than the row can hold")
    for path in (deep, extra):
        os.makedirs(path, exist_ok=True)
    c.keep_desktop()
    c.open({"save_dir": deep, "extra_dirs": [{"id": 1, "path": extra}], "next_folder_id": 2})
    from common import confirm_shortcuts
    confirm_shortcuts(c)
    s = open_settings(c, "screenshots")
    s.shot("long paths")
    c.be.move(s.win["x"] + 250, s.at("folder")[1])
    time.sleep(1.5)
    c.shot("hover")
    s.scroll()
    s.shot("shortcut row")
    c.eyes("paths and the 'To …' row are cut with '…', full path on hover, buttons stay in place")


@case("LOOK-23")
def look23(c):
    c.open()
    path = os.path.join(c.env.files, "Übersicht Ärger 😀.png")
    with open(os.path.join(c.env.files, "test.png"), "rb") as f:
        data = f.read()
    with open(path, "wb") as f:
        f.write(data)
    c.cleanup(lambda: os.unlink(path))
    c.second(path)
    ed = c.window_editor(SAND)
    c.be.clip_set("Grüße äöü".encode(), "text/plain")
    time.sleep(0.6)
    c.be.key("t")
    c.act(lambda: ed.tap(500, 100), 0.5, ed.win)
    c.act(lambda: c.be.key("Control", "v"), 0.8, ed.win)
    c.act(lambda: c.be.key("Return"), 1, ed.win)
    ed.park()
    c.shot("name and text")
    c.be.key("Control", "s")
    c.no_window()
    c.eq("saved name", c.files(), ["Übersicht Ärger 😀.png"])
    if c.files():
        saved = images.load(os.path.join(c.env.save, c.files()[0]))
        saved.save(os.path.join(c.env.out, "%s-%s-saved.png" % (c.id, c.be.name)))
        c.shots.append(os.path.join(c.env.out, "%s-%s-saved.png" % (c.id, c.be.name)))
    c.eyes("the name shows (an emoji may be a box); the saved picture shows the umlauts")
