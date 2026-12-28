"""EDIT: the editor. Most checks read the picture on the clipboard, which follows every edit.
Coordinates given to Editor methods are points from the picture's top left corner (the
default picture is 500 x 260 points); the file has two pixels per point."""
import os
import subprocess
import time

import common
import images
import ui
from framework import AREA, BACK, FILES, SAND, SAVE, SNAP_NAME, Stop, case

TEXT_AREA = (236, 440, 1000, 500)  # the headline of the backdrop
BLUE_BUTTON = lambda r, g, b: b > 190 and r < 110


# --- helpers ----------------------------------------------------------------------
def red_near(img, point, r=16):
    """Red pixels of the file around a picture point."""
    x, y = 2 * point[0], 2 * point[1]
    return images.red(img, (x - r, y - r, x + r, y + r))


def red_box(img):
    """Bounding box of the red in the file, in picture points."""
    box = images.red_bbox(img)
    return tuple(v // 2 for v in box) if box else None


def is_blue_button(img, pos):
    """A selected tool button is filled with the accent blue."""
    return BLUE_BUTTON(*img.pixel(pos[0] - 13, pos[1]))


def stable_clip(c, quiet=2.0, timeout=25):
    """The clipboard picture once it stopped changing: (hash, picture)."""
    end = time.time() + timeout
    last, since = c.clip_hash(), time.time()
    while time.time() - since < quiet and time.time() < end:
        time.sleep(0.4)
        now = c.clip_hash()
        if now != last:
            last, since = now, time.time()
    return last, c.clip()


def view(c, ed):
    """What the editor shows of the picture, pointer parked."""
    ed.park()
    w = ed.win
    time.sleep(0.8)
    return c.settle(ed.picture_area()).crop(ed.picture_area())


def start(c, settings=None):
    """App, a capture of the sand area and its editor."""
    c.open(settings)
    return c.editor()


def text_start(c):
    """Editor of an area with text: the picture is found by its background."""
    c.open()
    win = c.capture(TEXT_AREA)
    return ui.Editor(c, win, BACK)


def wait_red(c, at, what, r=20, timeout=20):
    c.wait(what, lambda: (lambda i: i and red_near(i, at, r))(c.clip()), timeout)
    return stable_clip(c)[1]


def latest(c, colour=SAND):
    common.tray(c, "latest")
    return c.window_editor(colour, "Open Latest Image")


def quit_app(c):
    """Waits until DyoSnap ended on its own; returns the seconds."""
    start = time.time()
    c.wait("DyoSnap quit", lambda: not c.running(), 20)
    c.may_quit = True
    return time.time() - start


def clip_red(c, label, at, r=20, want=True):
    img = c.clip()
    n = red_near(img, at, r) if img else 0
    return c.ok(label, (n > 0) == want, "%d red pixels" % n)


# --- cases ------------------------------------------------------------------------
@case("EDIT-01")
def edit01(c):
    ed = start(c)
    ed.park()
    img = c.shot("fresh editor")
    c.eq("windows", len(c.app_windows()), 1)
    c.ok("arrow tool selected (blue)", is_blue_button(img, ed.pos("arrow"))
         and not is_blue_button(img, ed.pos("rect")))
    x, y = ed.pos("colour")
    c.ok("colour is red", images.is_red(*img.pixel(x, y)), images.hexa(img.pixel(x, y)))
    clip = c.clip()
    c.eyes("undo and redo grey, camera button, name 'Snap <date> <time>' with chip PNG, "
           "'On the clipboard · %d × %d · 100%%', Save, Copy, '…', tool pill" % clip.size)


@case("EDIT-02")
def edit02(c):
    ed = start(c)
    c.key("a")
    img = ed.draw((60, 60), (300, 180))
    ed.park()
    c.shot("arrow")
    start_n, end_n = red_near(img, (60, 60), 40), red_near(img, (300, 180), 40)
    c.ok("red from the start to the release point", start_n and red_near(img, (180, 120), 20) and end_n)
    c.ok("head at the release point", end_n > 1.25 * start_n, "%d / %d red pixels at end / start" % (end_n, start_n))
    c.eyes("a handle at each end")


@case("EDIT-03")
def edit03(c):
    ed = start(c)
    c.key("l")
    img = ed.draw((60, 60), (300, 180))
    ed.park()
    c.shot("line")
    a, b = red_near(img, (60, 60), 40), red_near(img, (300, 180), 40)
    c.ok("straight red line", a and b and red_near(img, (180, 120), 12) and max(a, b) < 1.4 * min(a, b),
         "%d / %d red pixels at the ends" % (a, b))
    c.eyes("a handle at each end")


def changed_red(a, b):
    """Red pixels that b has and a has not: (count, bounding box in points)."""
    n, box = 0, [10**6, 10**6, 0, 0]
    for (y, ra), (_, rb) in zip(a.rows(), b.rows()):
        if ra == rb:
            continue
        for x in range(0, len(ra), 3):
            if images.is_red(*rb[x:x + 3]) and not images.is_red(*ra[x:x + 3]):
                n += 1
                box = [min(box[0], x // 3), min(box[1], y), max(box[2], x // 3 + 1), max(box[3], y + 1)]
    return n, tuple(v // 2 for v in box) if n else None


def outline(c, ed, tool, plain, shifted):
    """Draw a shape and a second one with Shift; returns both pictures and their boxes."""
    c.key(tool)
    first = ed.draw(*plain)
    one = red_box(first)
    second = ed.draw(*shifted, hold=("shift",))
    second = stable_clip(c)[1]
    two = changed_red(first, second)[1]
    ed.park()
    c.shot("shapes")
    return first, one, second, two


@case("EDIT-04")
def edit04(c):
    ed = start(c)
    first, one, second, two = outline(c, ed, "r", ((40, 40), (200, 140)), ((260, 40), (440, 150)))
    c.ok("red rectangle outline", one and abs((one[2] - one[0]) - 160) <= 8 and abs((one[3] - one[1]) - 100) <= 8
         and red_near(first, (120, 90), 30) == 0 and red_near(first, (120, 40), 10) > 0, "%s" % (one,))
    w, h = two[2] - two[0], two[3] - two[1]
    c.ok("Shift makes a square", abs(w - h) <= 3, "%dx%d points" % (w, h))
    c.eyes("dashed frame with 4 handles around the last rectangle")


@case("EDIT-05")
def edit05(c):
    ed = start(c)
    first, one, second, two = outline(c, ed, "o", ((40, 40), (200, 140)), ((260, 40), (440, 150)))
    c.ok("oval", one and abs((one[2] - one[0]) - 160) <= 8 and abs((one[3] - one[1]) - 100) <= 8
         and red_near(first, (45, 45), 8) == 0 and red_near(first, (120, 40), 10) > 0, "%s" % (one,))
    w, h = two[2] - two[0], two[3] - two[1]
    corner = red_near(second, (two[0] + 5, two[1] + 5), 8)
    c.ok("Shift makes an exact circle", abs(w - h) <= 3 and corner == 0, "%dx%d points" % (w, h))


@case("EDIT-06")
def edit06(c):
    ed = start(c)
    c.key("p")
    before = c.clip_hash()
    pts = [ed.screen(*p) for p in ((60, 200), (160, 60), (260, 200), (360, 60))]
    c.input("press", *pts[0], "to", *pts[1], "to", *pts[2], "to", *pts[3], "release", *pts[3])
    img = c.clip_changed(before)
    c.ok("freehand red line follows the pointer",
         all(red_near(img, p, 24) for p in ((60, 200), (160, 60), (260, 200), (360, 60))))
    h = stable_clip(c)[0]
    ed.tap(450, 230)
    time.sleep(6)
    after = c.clip()
    dot = red_near(after, (450, 230), 20)
    c.note("a click without a drag adds %s" % ("a single dot" if dot else "nothing"))
    c.ok("no other change", (c.clip_hash() == h) or dot > 0)
    ed.park()
    c.shot("pen")


@case("EDIT-07")
def edit07(c):
    ed = text_start(c)
    plain = c.clip()

    def dark(img, y0, y1):
        return images.find(img, lambda r, g, b: r < 90 and g < 90 and b < 90, (0, y0, img.width, y1))[0]

    def yellow(r, g, b):
        return r > 190 and g > 170 and b < 150

    c.key("h")
    ed.colour("yellow")
    w, h = plain.width // 2, plain.height // 2
    img = ed.draw((20, h // 2), (w // 2, h // 2))
    n, box = images.find(img, yellow)
    height = (box[3] - box[1]) // 2 if box else 0
    c.ok("wide stroke", height >= 12, "%d points high" % height)
    kept = dark(img, 0, img.height)
    c.ok("see-through, dark text stays dark", kept >= 0.85 * dark(plain, 0, plain.height),
         "%d of %d dark pixels" % (kept, dark(plain, 0, plain.height)))
    before = c.clip_hash()
    pts = [ed.screen(*p) for p in ((w // 2 + 40, 4), (w // 2 + 140, h - 4), (w - 20, 4))]
    c.input("keydown", "shift", "press", *pts[0], "to", *pts[1], "to", *pts[2], "release", *pts[2], "wait", 3,
            "keyup", "shift")
    c.clip_changed(before)
    img = stable_clip(c)[1]
    low = images.find(img, yellow, (w, img.height - 20, 2 * w, img.height))[0]
    c.ok("with Shift one straight line", low == 0 and images.find(img, yellow, (w + 100, 0, 2 * w, 30))[0] > 200,
         "%d stroke pixels at the detour" % low)
    ed.park()
    c.shot("highlighter")


def type_text(c, ed, at, *commands):
    c.key("t")
    ed.tap(*at)
    time.sleep(1)
    c.input(*commands)


@case("EDIT-08")
def edit08(c):
    ed = start(c)
    before = c.clip_hash()
    type_text(c, ed, (80, 60), "type", "abc", "keydown", "shift", "key", "return", "wait", 2, "keyup", "shift",
              "type", "def", "key", "return")
    c.clip_changed(before)
    img = stable_clip(c)[1]
    box = red_box(img)
    c.ok("red text where clicked", box and abs(box[0] - 80) <= 20 and abs(box[1] - 60) <= 25, "%s" % (box,))
    c.ok("two lines", box and box[3] - box[1] >= 24, "%d points high" % (box[3] - box[1] if box else 0))
    ed.park()
    c.shot("two lines")
    c.eyes("the lines read abc and def, no text input box is left")


@case("EDIT-09")
def edit09(c):
    ed = start(c)
    before = c.clip_hash()
    type_text(c, ed, (80, 60), "type", "xyz", "wait", 0.5, "key", "escape")
    c.clip_changed(before)
    h, img = stable_clip(c)
    c.ok("Esc keeps the text", images.red(img) > 100, "%d red pixels" % images.red(img))
    ed.tap(300, 180)
    time.sleep(1)
    c.key("return")
    time.sleep(5)
    c.ok("the empty box adds no shape", c.clip_hash() == h)
    c.key("cmd+z")
    c.clip_changed(h)
    img = stable_clip(c)[1]
    c.ok("one undo removes xyz", images.red(img) == 0, "%d red pixels left" % images.red(img))


@case("EDIT-10", timeout=300)
def edit10(c):
    ed = start(c)
    before = c.clip_hash()
    type_text(c, ed, (80, 60), "type", "iii", "key", "return")
    c.clip_changed(before)
    h, img = stable_clip(c)
    old = red_box(img)
    on_text = ed.screen((old[0] + old[2]) // 2, (old[1] + old[3]) // 2)

    def edit(*commands):
        c.input("dclick", on_text[0], on_text[1])
        time.sleep(1.5)
        c.input(*commands)

    edit("key", "cmd+a", "type", "WWWWWW", "key", "return")
    c.clip_changed(h)
    h, img = stable_clip(c)
    new = red_box(img)
    c.ok("text changes in place", new and abs(new[0] - old[0]) <= 4 and abs(new[1] - old[1]) <= 6
         and new[2] - new[0] > 2 * (old[2] - old[0]), "%s -> %s" % (old, new))
    edit("key", "cmd+a", "key", "delete", "key", "return")
    c.clip_changed(h)
    h, img = stable_clip(c)
    c.ok("cleared text is removed", images.red(img) == 0, "%d red pixels" % images.red(img))
    c.key("cmd+z")
    c.clip_changed(h)
    img = stable_clip(c)[1]
    c.ok("Command-Z brings it back", images.red(img) > 100, "%d red pixels" % images.red(img))


@case("EDIT-11")
def edit11(c):
    ed = start(c)
    c.key("r")
    ed.draw((300, 140), (440, 220))
    c.key("c")
    ed.drag((60, 50), (300, 180))
    time.sleep(2)
    before = c.clip_hash()
    c.input("type", "here", "key", "return")
    c.clip_changed(before)
    img = stable_clip(c)[1]
    text = images.red(img, (80, 60, 260, 140))
    c.ok("text at the start point", text > 100, "%d red pixels" % text)
    c.ok("arrow to the object", red_near(img, (240, 145), 60) > 0 and red_near(img, (296, 178), 24) > 0)
    ed.park()
    c.shot("arrow with text")
    c.eyes("the text reads 'here' and stands at the start point, the arrow head is on the rectangle")


@case("EDIT-12", timeout=300)
def edit12(c):
    ed = start(c)
    c.key("r")
    ed.draw((300, 140), (440, 220))
    c.key("c")
    ed.tap(330, 180)  # inside the rectangle: a click on its outline would select it
    time.sleep(2)
    before = c.clip_hash()
    c.input("type", "note", "key", "return")
    c.clip_changed(before)
    h, img = stable_clip(c)
    n, box = images.find(img, images.is_red, (0, 0, 560, img.height))
    box = tuple(v // 2 for v in box) if box else None
    c.ok("tip at the click, text up and left", box and box[0] < 290 and box[1] < 150
         and red_near(img, (324, 176), 30) > 0, "%s" % (box,))
    ed.park()
    c.shot("click arrow text")
    text_at = ed.screen(box[0] + 12, box[1] + 10)
    c.input("move", text_at[0], text_at[1], "wait", 1, "dclick", text_at[0], text_at[1])
    time.sleep(1.5)
    c.input("key", "cmd+a", "type", "WWWWWWWW", "key", "return")
    c.clip_changed(h)
    img = stable_clip(c)[1]
    c.ok("text edited, arrow kept", red_near(img, (324, 176), 30) > 0)
    ed.park()
    c.shot("after double click")
    c.eyes("first 'note', then the changed text, the arrow unchanged")


@case("EDIT-13")
def edit13(c):
    ed = start(c)
    c.key("n")
    spots = ((60, 60), (160, 60), (260, 60))
    for p in spots:
        ed.draw(p, p)
    img = stable_clip(c)[1]
    c.ok("3 red circles", all(red_near(img, p, 24) > 300 for p in spots))
    ed.park()
    c.shot("markers")
    c.eyes("white numbers 1, 2, 3")


@case("EDIT-14", timeout=300)
def edit14(c):
    ed = start(c)
    c.key("n")
    for p in ((60, 60), (160, 60), (260, 60)):
        ed.draw(p, p)
    c.key("a")
    ed.tap(160, 60)
    time.sleep(1.5)
    ed.key_change("delete")
    img = stable_clip(c)[1]
    c.ok("marker 2 deleted", red_near(img, (160, 60), 12) == 0)
    c.key("n")
    ed.draw((100, 180), (100, 180))
    stable_clip(c)
    c.key("a")  # deselect: a picked colour would also recolour the selected marker
    ed.tap(400, 130)
    time.sleep(1.5)
    c.key("n")
    ed.colour("yellow")
    ed.draw((300, 180), (300, 180))
    img = stable_clip(c)[1]
    c.ok("a red and a yellow marker", red_near(img, (100, 180), 24) > 300
         and images.find(img, lambda r, g, b: r > 230 and g > 180 and b < 80, (576, 336, 624, 384))[0] > 300)
    ed.park()
    c.shot("markers")
    c.eyes("the new red marker is 4, the yellow one 5 with a black number")


@case("EDIT-15")
def edit15(c):
    ed = text_start(c)
    plain = c.clip()
    w, h = plain.width // 2, plain.height // 2
    c.key("b")
    before = c.clip_hash()
    ed.drag((8, 4), (260, h - 4))
    c.clip_changed(before)
    one = stable_clip(c)[1]
    rect = (24, 16, 512, plain.height - 16)

    def dark(img):
        return images.find(img, lambda r, g, b: r < 70 and g < 70 and b < 70, rect)[0]

    c.ok("no dark letter pixels left in the area", dark(one) < 0.03 * dark(plain),
         "%d of %d" % (dark(one), dark(plain)))
    ed.drag((300, 4), (350, 20), hold=("shift",))
    two = stable_clip(c)[1]
    n, box = 0, None
    xs, ys = [], []
    for (y, ra), (_, rb) in zip(one.rows(), two.rows()):
        for x in range(0, len(ra), 3):
            if abs(ra[x] - rb[x]) > 6:
                xs.append(x // 3)
                ys.append(y)
    size = (max(xs) - min(xs), max(ys) - min(ys)) if xs else (0, 0)
    c.ok("Shift gives a square", xs and abs(size[0] - size[1]) <= 6, "%dx%d pixels" % size)
    hashed = c.clip_hash()
    ed.colour("blue")
    time.sleep(4)
    c.ok("colour does not change a blur", c.clip_hash() == hashed)
    ed.park()
    c.shot("blurred headline")
    c.keep(c.clip_bytes(), "blurred.png")
    c.shots.append(os.path.join(c.env.out, "%s-macos-blurred.png" % c.id))
    c.eyes("no letter can be read in the area, also zoomed in (blurred.png); soft colour blocks")


def swatch_positions(ed):
    cx, _ = ed.pos("colour")
    for i, name in enumerate(ui.SWATCHES):
        yield name, (cx + 40 * (i % 5), ed.win["y"] + ed.win["h"] - (175 if i < 5 else 135))


@case("EDIT-16", timeout=420)
def edit16(c):
    ed = start(c)
    ed.click("colour")
    time.sleep(2)
    img = c.shot("colour popover")
    wanted = {name: img.pixel(x + 6, y + 6) for name, (x, y) in swatch_positions(ed)}
    c.eq("different swatch colours", len(set(wanted.values())), 10)
    c.key("escape")
    time.sleep(1)
    c.key("l")
    wrong, popover_stays = [], []
    for i, name in enumerate(ui.SWATCHES):
        ed.tap(485, 8)  # deselect: a picked colour would also recolour the last line
        time.sleep(1)
        ed.colour(name)
        stable_clip(c, quiet=1.5)
        y = 16 + 25 * i
        before = c.clip_hash()
        ed.drag((40, y), (460, y))
        got = c.clip_changed(before).pixel(500, 2 * y)
        if not images.near(got, wanted[name], 14):
            wrong.append("%s %s (swatch %s)" % (name, images.hexa(got), images.hexa(wanted[name])))
    c.ok("each line has the chosen colour", not wrong, ", ".join(wrong) or "10 of 10")
    ed.park()
    c.shot("ten lines")
    c.ok("popover closed after the pick",
         not images.near(c.screen().pixel(*dict(swatch_positions(ed))["green"]), wanted["green"], 10))
    c.eyes("10 swatches with tooltips and 'Custom…', a blue ring around the current one, popover gone")


def slider(c, ed, right):
    y = ed.pos("colour")[1]
    a, b = ed.pos("slider_left")[0], ed.pos("slider_right")[0]
    c.drag(a + 20, y, b + 20 if right else a - 20, y)
    time.sleep(1.5)


@case("EDIT-18", timeout=360)
def edit18(c):
    ed = start(c)
    counts = {}
    for right in (False, True):
        slider(c, ed, right)
        row = 180 if right else 50
        for tool, p1, p2 in (("l", (20, row), (140, row)), ("t", (200, row - 20), None), ("n", (400, row), None)):
            c.key(tool)
            before = c.clip_hash()
            if tool == "l":
                ed.drag(p1, p2)
            elif tool == "t":
                ed.tap(*p1)
                time.sleep(1)
                c.input("type", "WW", "key", "return")
            else:
                ed.tap(*p1)
            c.clip_changed(before)
            stable_clip(c)
            # A new text or marker stays selected, and the slider would change it too.
            if tool != "l":
                c.key("escape")
                time.sleep(1.5)
    img = stable_clip(c)[1]
    for right, row in ((False, 50), (True, 180)):
        band = lambda x0, x1: images.red(img, (2 * x0, 2 * (row - 40), 2 * x1, 2 * (row + 70)))
        counts[right] = (band(20, 140), band(190, 330), band(360, 460))
    for i, name in enumerate(("line", "text", "marker")):
        a, b = counts[False][i], counts[True][i]
        c.ok("%s thicker or larger at the right end" % name, a and b > 1.8 * a, "%d -> %d red pixels" % (a, b))
    ed.park()
    c.shot("thin and thick")


@case("EDIT-19", timeout=420)
def edit19(c):
    ed = start(c)
    c.key("r")
    ed.draw((80, 60), (400, 200))
    red_thin = images.red(stable_clip(c)[1])

    def blue(img):
        return images.find(img, lambda r, g, b: b > 200 and r < 90)

    def state():
        img = stable_clip(c)[1]
        if images.red(img):
            return "red", images.red(img)
        return "blue", blue(img)[0]

    slider(c, ed, False)
    thin = state()
    ed.colour("blue")
    stable_clip(c)
    slider(c, ed, True)
    thick = state()
    c.ok("turns blue and thicker", thick[0] == "blue" and thick[1] > 1.5 * thin[1], "%s %d" % thick)
    ed.park()
    c.shot("blue and thick")
    c.key("cmd+z")
    one = state()
    c.ok("first Command-Z takes back the whole slider drag", one[0] == "blue" and abs(one[1] - thin[1]) < 0.1 * thin[1],
         "%s %d (thin %d)" % (one + (thin[1],)))
    c.key("cmd+z")
    two = state()
    c.ok("second takes back the colour", two[0] == "red", "%s %d" % two)
    c.key("cmd+shift+z")
    c.key("cmd+shift+z")
    time.sleep(2)
    redo = state()
    c.ok("redo restores both", redo[0] == "blue" and abs(redo[1] - thick[1]) < 0.1 * thick[1], "%s %d" % redo)
    def drag_slider(right):  # the clipboard follows a moment later
        h = stable_clip(c)[0]
        slider(c, ed, right)
        c.clip_changed(h)

    c.key("a")  # undo and redo drop the selection: click the outline again
    ed.tap(80, 130)
    time.sleep(1.5)
    drag_slider(False)
    middle = state()
    drag_slider(True)
    c.key("cmd+z")
    back = state()
    c.ok("of two drags only the second is taken back", abs(back[1] - middle[1]) < 0.1 * middle[1],
         "%d, want %d" % (back[1], middle[1]))
    c.eyes("one drag in the 'Custom…' colour picker is one undo step (not scripted)")


@case("EDIT-20", timeout=300)
def edit20(c):
    ed = start(c)
    ed.colour("green")
    time.sleep(1)
    slider(c, ed, True)
    ed.park()
    c.shot("green and wide, before the quit")
    common.tray(c, "quit")
    quit_app(c)
    saved = c.settings()
    c.env.log("  settings after quit: color %s width %s" % (saved.get("color"), saved.get("width")))
    c.launch()
    c.may_quit = False
    ed = common.open_picture(c, "test.png", SAND)
    stable_clip(c, quiet=3)  # opening copies the picture: wait, then draw
    c.key("l")
    img = ed.draw((20, 30), (180, 30))
    n, box = images.find(img, lambda r, g, b: g > 150 and r < 110 and b < 140)
    height = (box[3] - box[1]) if box else 0
    c.ok("still green", n > 500, "%d green pixels" % n)
    c.ok("still wide", height >= 18, "line %d pixels high" % height)  # width 20; thin is under 10
    ed.park()
    c.shot("after the restart")


@case("EDIT-21", timeout=300)
def edit21(c):
    ed = start(c)
    c.key("r")
    ed.draw((40, 120), (200, 220))
    c.key("a")
    ed.draw((260, 40), (440, 40))
    h = stable_clip(c)[0]
    ed.tap(350, 40)
    time.sleep(1.5)
    ed.drag((350, 40), (350, 90))
    c.clip_changed(h)
    h, img = stable_clip(c)
    c.ok("arrow moved", red_near(img, (350, 40), 20) == 0 and red_near(img, (350, 90), 20) > 0)
    ed.drag((40, 170), (70, 150))
    c.clip_changed(h)
    h, img = stable_clip(c)
    c.ok("rectangle moved by its outline", red_near(img, (40, 190), 12) == 0 and red_near(img, (70, 150), 16) > 0)
    ed.tap(150, 10)
    time.sleep(1)
    ed.drag((130, 150), (170, 170))  # inside the empty rectangle
    time.sleep(4)
    img = stable_clip(c)[1]
    c.ok("its inside is not a hit", red_near(img, (70, 150), 16) > 0 and red_near(img, (230, 150), 16) > 0)
    ed.park()
    c.shot("moved")


@case("EDIT-22", timeout=300)
def edit22(c):
    ed = start(c)
    c.key("r")
    ed.draw((80, 60), (300, 180))
    h = stable_clip(c)[0]
    selected = view(c, ed)
    c.key("escape")
    time.sleep(1.5)
    esc = view(c, ed)
    c.ok("Esc removes the selection frame", images.differing(selected, esc) > 100 and c.app_window() is not None,
         "%d points changed" % images.differing(selected, esc))
    ed.tap(80, 120)
    time.sleep(1.5)
    again = view(c, ed)
    c.ok("selected again", images.differing(esc, again) > 100)
    ed.tap(440, 230)
    time.sleep(1.5)
    empty = view(c, ed)
    c.ok("a click on an empty spot removes it", images.differing(empty, esc) == 0,
         "%d points differ from the deselected view" % images.differing(empty, esc))
    c.eq("the shape stays", c.clip_hash(), h)
    c.shot("deselected")


@case("EDIT-23", timeout=420)
def edit23(c):
    ed = start(c)
    c.key("a")
    ed.draw((40, 40), (160, 40))
    h = stable_clip(c)[0]
    ed.drag((160, 40), (200, 100))
    c.clip_changed(h)
    h, img = stable_clip(c)
    c.ok("arrow end follows, the other stays", red_near(img, (196, 98), 24) > 0 and red_near(img, (42, 40), 24) > 0)
    c.key("cmd+z", "cmd+z")  # the handle drag and the arrow
    time.sleep(3)
    for tool, p1, p2 in (("r", (260, 30), (340, 90)), ("o", (60, 90), (140, 130))):
        c.key(tool)
        h = stable_clip(c)[0]
        ed.drag(p1, p2)
        c.clip_changed(h)
        h, before = stable_clip(c)
        hold = ("shift",) if tool == "o" else ()
        ed.drag(p2, (p2[0] + 60, p2[1] + 30), hold=hold)
        c.clip_changed(h)
        h, after = stable_clip(c)
        n, box = changed_red(before, after)
        x0, y0, x1, y1 = box
        if tool == "r":
            c.ok("rectangle corner follows, the opposite stays", abs(x1 - (p2[0] + 60)) <= 6
                 and abs(y1 - (p2[1] + 30)) <= 6 and red_near(after, (p1[0], p1[1] + 20), 12) > 0,
                 "corner at %d,%d" % (x1, y1))
        else:
            w, hh = x1 - p1[0], y1 - p1[1]
            c.ok("oval with Shift becomes a circle", abs(w - hh) <= 8, "%dx%d points" % (w, hh))
    c.key("b")
    h = stable_clip(c)[0]
    ed.drag((240, 60), (280, 90))  # over the rectangle's edge: a blur of plain sand changes nothing
    c.clip_changed(h)
    ed.park()
    c.shot("blur before the handle drag")
    h = stable_clip(c)[0]
    ed.drag((280, 90), (340, 110), hold=("shift",))
    c.clip_changed(h)
    ed.park()
    c.shot("blur after the handle drag with Shift")
    c.eyes("the blur area became a square; text, pen, highlighter and markers show no handles")


@case("EDIT-24")
def edit24(c):
    ed = start(c)
    c.key("l")
    ed.draw((40, 60), (200, 60))
    ed.draw((40, 180), (200, 180))
    h = stable_clip(c)[0]
    c.key("a")
    ed.tap(120, 60)
    time.sleep(1.5)
    c.key("fwddelete")  # the Delete key
    c.clip_changed(h)
    h, img = stable_clip(c)
    c.ok("Delete removes the selected shape", red_near(img, (120, 60)) == 0 and red_near(img, (120, 180)) > 0)
    ed.tap(120, 180)
    time.sleep(1.5)
    c.key("delete")  # the Backspace key
    c.clip_changed(h)
    img = stable_clip(c)[1]
    c.ok("Backspace removes the selected shape", images.red(img) == 0, "%d red pixels" % images.red(img))


def icon_light(img, pos):
    x, y = pos
    return max(max(img.pixel(i, j)) for i in range(x - 8, x + 9) for j in range(y - 8, y + 9))


@case("EDIT-25", timeout=300)
def edit25(c):
    ed = start(c)
    ed.park()
    grey = icon_light(c.screen(), ed.pos("undo"))
    c.key("l")
    rows = (50, 130, 210)
    for y in rows:
        ed.draw((40, y), (200, y))

    def shapes():
        img = stable_clip(c)[1]
        return [bool(red_near(img, (120, y))) for y in rows]

    for i in range(3):
        ed.key_change("cmd+z")
    c.eq("after 3 undos", shapes(), [False, False, False])
    ed.park()
    img = c.shot("all undone")
    c.ok("undo grey, redo not", abs(icon_light(img, ed.pos("undo")) - grey) < 30
         and icon_light(img, ed.pos("redo")) > grey + 50)
    ed.key_change("cmd+shift+z")
    ed.key_change("cmd+shift+z")
    c.eq("after 2 redos", shapes(), [True, True, False])
    h = c.clip_hash()
    ed.click("undo")
    c.clip_changed(h)
    c.eq("round undo button", shapes(), [True, False, False])
    h = c.clip_hash()
    ed.click("redo")
    c.clip_changed(h)
    c.eq("round redo button", shapes(), [True, True, False])
    ed.draw((300, 100), (460, 100))
    h = stable_clip(c)[0]
    ed.click("redo")
    time.sleep(4)
    ed.park()
    img = c.shot("new shape after undo")
    c.ok("a new shape disables redo", c.clip_hash() == h and abs(icon_light(img, ed.pos("redo")) - grey) < 30)


@case("EDIT-26", timeout=600)
def edit26(c):
    ed = start(c)
    c.key("n")
    spots = [(30 + 55 * i, 30 + 50 * j) for j in range(5) for i in range(9)]
    words = []
    for p in spots:
        words += ["click", *ed.screen(*p), "wait", 0.5]
    c.input(*words)
    img = stable_clip(c, quiet=4, timeout=60)[1]
    c.eq("markers placed", sum(red_near(img, p, 20) > 100 for p in spots), 45)
    ed.park()
    c.shot("45 markers")
    for i in range(4):  # more presses than there are steps
        c.input(*(["key", "cmd+z", "wait", 0.4] * 11))
    img = stable_clip(c, quiet=4, timeout=60)[1]
    left = sum(red_near(img, p, 20) > 100 for p in spots)
    c.eq("markers left after 44 undos (40 steps kept)", left, 5)
    c.shot("after undo")


def crop_frame(c, ed, p1, p2):
    c.key("x")
    ed.drag(p1, p2)
    time.sleep(1.5)


def dimmed(c, ed, plain, p=(450, 230)):
    """Is a picture point outside the crop frame darker than without a frame?"""
    now = view(c, ed)
    area = ed.picture_area()
    x, y = ed.screen(*p)
    return sum(now.pixel(x - area[0], y - area[1])) < sum(plain.pixel(x - area[0], y - area[1])) - 40


@case("EDIT-27", timeout=300)
def edit27(c):
    ed = start(c)
    c.key("a")
    ed.draw((100, 60), (200, 120))
    c.key("escape")
    time.sleep(1)
    plain = view(c, ed)
    crop_frame(c, ed, (60, 30), (360, 200))
    c.shot("crop frame")
    c.ok("outside of the frame is dimmed", dimmed(c, ed, plain))
    h = c.clip_hash()
    c.key("return")
    img = c.clip_changed(h)
    c.ok("picture has the frame's size", abs(img.width - 600) <= 4 and abs(img.height - 340) <= 4,
         "%dx%d" % img.size)
    c.ok("arrow in the right place", red_near(img, (40, 30), 30) > 0 and red_near(img, (138, 89), 30) > 0)
    time.sleep(2)
    ed = ui.Editor(c, c.app_window(), SAND)
    c.key("a")
    h = stable_clip(c)[0]
    ed.drag((90, 60), (90, 100))
    img = c.clip_changed(h)
    c.ok("still movable", red_near(img, (40, 30), 16) == 0 and red_near(img, (40, 70), 30) > 0)
    ed.park()
    c.shot("cropped")
    c.eyes("the frame shows its size 'W × H', the status line shows %d × %d" % img.size)


@case("EDIT-29", timeout=420)
def edit29(c):
    ed = start(c)
    c.key("a")
    ed.draw((100, 60), (200, 120))
    c.key("escape")
    time.sleep(1)
    h = stable_clip(c)[0]
    plain = view(c, ed)

    def gone(label, button):
        time.sleep(1)
        frame = dimmed(c, ed, plain)
        img = c.shot(label)
        c.ok("%s: no frame, %s blue" % (label, button), not frame and is_blue_button(img, ed.pos(button)),
             "frame and dimming %s" % ("still there" if frame else "gone"))
        c.key("return")
        time.sleep(4)
        c.ok("%s: Enter crops nothing" % label, c.clip_hash() == h)
        if c.clip_hash() != h:
            c.key("cmd+z")
            stable_clip(c)

    c.key("x")
    ed.drag((100, 100), (102, 102))
    time.sleep(1)
    c.key("a")
    gone("tiny frame", "arrow")
    crop_frame(c, ed, (60, 30), (360, 200))
    c.key("a")
    gone("key A", "arrow")
    crop_frame(c, ed, (60, 30), (360, 200))
    c.key("t")
    time.sleep(1)
    c.key("escape")
    gone("key T and Esc", "text")
    crop_frame(c, ed, (60, 30), (360, 200))
    ed.click("rect")
    gone("Rectangle button", "rect")


@case("EDIT-30")
def edit30(c):
    ed = start(c)
    ed.click("resize")
    time.sleep(2)
    c.shot("resize dialog")
    c.click(*resize_at(ed, "50"))
    time.sleep(1.5)
    h = c.clip_hash()
    c.click(*resize_at(ed, "resize"))
    img = c.clip_changed(h)
    c.ok("half the size", abs(img.width - 500) <= 1 and abs(img.height - 260) <= 1, "%dx%d" % img.size)
    time.sleep(2)
    c.shot("after resize")
    c.eyes("dialog 'Resize picture' with Width, Height (px), 'Keep proportions' on, 25%, 50%, 75%, Cancel, "
           "Resize; status line shows the new size")


def resize_at(ed, name):
    """Buttons of the resize dialog, from the middle of the editor window."""
    dx, dy = ui.RESIZE[name]
    return ed.win["x"] + ed.win["w"] // 2 + dx, ed.win["y"] + ed.win["h"] // 2 + dy


def type_size(c, ed, field, value):
    c.click(*resize_at(ed, field))
    time.sleep(1)
    c.input("key", "cmd+a", "type", value, "wait", 0.5, "key", "return")


@case("EDIT-31", timeout=480)
def edit31(c):
    c.open()
    ed = common.open_picture(c, "test.png", SAND)

    def open_dialog():
        ed.win = c.app_window()
        ed.click("resize")
        time.sleep(2)

    def size_after(label, field, value, want):
        before = c.clip_hash()
        open_dialog()
        type_size(c, ed, field, value)
        img = c.clip_changed(before)
        c.eq(label, "%dx%d" % img.size, want)
        time.sleep(2)

    size_after("Height follows Width, Enter applies", "width", "600", "600x450")
    open_dialog()  # the switch is on again in every new dialog
    c.click(*resize_at(ed, "keep"))
    time.sleep(1)
    c.shot("dialog with the switch off")
    switched = c.screen()
    before = c.clip_hash()
    type_size(c, ed, "height", "200")
    img = c.clip_changed(before)
    c.eq("with the switch off only one value changes", "%dx%d" % img.size, "600x200")
    time.sleep(2)
    h = c.clip_hash()
    for name, leave in (("Esc", lambda: c.key("escape")), ("Cancel", lambda: c.click(*resize_at(ed, "cancel"))),
                        ("a click outside", lambda: c.click(ed.win["x"] + 40, ed.win["y"] + ed.win["h"] // 2))):
        ed.win = c.app_window()
        closed = view(c, ed)
        open_dialog()
        leave()
        time.sleep(2)
        now = view(c, ed)
        c.shot("after " + name)
        c.ok("%s closes without change" % name, images.differing(closed, now) == 0 and c.clip_hash() == h,
             "%d points differ" % images.differing(closed, now))


@case("EDIT-32", timeout=300)
def edit32(c):
    ed = start(c)
    c.key("l")
    ed.draw((40, 60), (400, 60))
    h = stable_clip(c)[0]
    ed.click("resize")
    time.sleep(2)
    c.click(*resize_at(ed, "75"))
    time.sleep(1.5)
    c.click(*resize_at(ed, "resize"))
    img = c.clip_changed(h)
    c.ok("resized to 75 %", abs(img.width - 751) <= 2 and abs(img.height - 391) <= 2, "%dx%d" % img.size)
    time.sleep(2)
    small = ui.Editor(c, c.app_window(), SAND)
    h = stable_clip(c)[0]
    c.key("a")
    small.tap(150, 45)
    time.sleep(1)
    c.key("delete")
    time.sleep(4)
    c.ok("the shape cannot be selected", c.clip_hash() == h)
    c.key("cmd+z")
    c.clip_changed(h)
    img = stable_clip(c)[1]
    c.ok("undo restores the size", abs(img.width - 1001) <= 1, "%dx%d" % img.size)
    time.sleep(2)
    ed = ui.Editor(c, c.app_window(), SAND)
    h = stable_clip(c)[0]
    ed.tap(220, 60)
    time.sleep(1.5)
    c.key("delete")
    img = c.clip_changed(h)
    c.ok("and the movable shape", images.red(img) == 0, "deleted after selecting it")


@case("EDIT-33", timeout=360)
def edit33(c):
    ed = start(c)

    c.key("r")
    ed.draw((230, 110), (270, 150))  # a mark that shows the zoom also when the picture fills the window
    c.key("escape")

    def width():
        ed.park()
        time.sleep(1)
        img = c.settle()
        ed.win = c.app_window()
        box = images.red_bbox(img, ed.picture_area())
        return box[2] - box[0] if box else 0

    fit = width()
    c.key("cmd+=", "cmd+=", "cmd+=")
    up = width()
    c.shot("zoomed in")
    c.key("cmd+-")
    down = width()
    c.key("cmd+0")
    back = width()
    c.ok("percent rises, falls, returns to fit", up > down > fit and abs(back - fit) <= 2,
         "a 40 point square: %d -> %d -> %d -> %d" % (fit, up, down, back))
    c.key("cmd+=", "cmd+=")
    c.pause(2)
    ed.win = c.app_window()
    c.click(ed.win["x"] + ed.win["w"] // 2 + 40, ed.win["y"] + 40)  # the size in the status line
    again = width()
    c.ok("a click on the size fits", abs(again - fit) <= 2, "%d points" % again)
    img = c.shot("fit again")
    ed.win = c.app_window()
    c.ok("the interface does not get bigger", is_blue_button(img, ed.pos("rect")))  # still in its place


@case("EDIT-34", timeout=360)
def edit34(c):
    ed = start(c)
    c.key("r")
    ed.draw((100, 100), (130, 120))
    c.key("escape")
    centre = ed.screen(115, 110)

    def look():
        time.sleep(2)
        img = c.settle()
        box = images.red_bbox(img, ed.picture_area())
        return box

    mid = lambda b: ((b[0] + b[2]) // 2, (b[1] + b[3]) // 2)

    def zoom_at(point, steps):
        words = ["move", *point, "wait", 1, "keydown", "cmd"]
        words += ["scroll", 60, 0, "wait", 1.5] * steps
        c.input(*words, "keyup", "cmd")
        return look()

    # A picture narrower than the window stays centred: zoom until it overflows, then measure.
    before = zoom_at(centre, 2)
    pointer = mid(before)
    zoomed = zoom_at(pointer, 1)
    ed.park()
    c.shot("zoomed with Command and scroll")
    c.ok("zoom changes around the pointer", zoomed and zoomed[2] - zoomed[0] > 1.2 * (before[2] - before[0])
         and abs(mid(zoomed)[0] - pointer[0]) <= 15 and abs(mid(zoomed)[1] - pointer[1]) <= 15,
         "rectangle %s -> %s" % (before, zoomed))
    c.input("move", *centre, "scroll", -60, -60)
    moved = look()
    c.ok("a plain scroll moves the picture", moved and moved != zoomed
         and abs((moved[2] - moved[0]) - (zoomed[2] - zoomed[0])) <= 4, "%s -> %s" % (zoomed, moved))
    c.input("move", *centre, *(["scroll", -900, -900, "wait", 0.3] * 5))
    look()
    img = c.shot("scrolled to the end")
    area = ed.picture_area()
    c.ok("the picture stays in view", images.count(img, SAND, area) > 0.3 * (area[2] - area[0]) * (area[3] - area[1]))


@case("EDIT-35", timeout=480)
def edit35(c):
    ed = start(c)
    wrong = []
    for name, key in ui.TOOL_KEYS.items():
        c.key(key)
        time.sleep(1.2)
        if not is_blue_button(c.screen(), ed.pos(name)):
            wrong.append("%s (%s)" % (name, key.upper()))
    c.ok("each key turns its button blue", not wrong, ", ".join(wrong) or "11 of 11")
    parts = []
    for name in list(ui.TOOL_KEYS) + ["resize"]:
        x, y = ed.pos(name)
        c.move(x, y)
        time.sleep(2.5)
        part = os.path.join(c.env.tmp, "tip-%s.png" % name)
        with open(part, "wb") as f:
            f.write(c.vm.screenshot())
        parts.append((part, x, y))
    out = os.path.join(c.env.out, "%s-macos-1.png" % c.id)
    args, chain = [], ""
    for i, (path, x, y) in enumerate(parts):
        args += ["-i", path]
        chain += "[%d:v]crop=1000:160:%d:%d[v%d];" % (i, max(0, min(2840, 2 * x - 500)), 2 * y - 120, i)
    layout = "|".join("%d_%d" % (1000 * (i % 3), 160 * (i // 3)) for i in range(len(parts)))
    chain += "".join("[v%d]" % i for i in range(len(parts))) + "xstack=inputs=%d:layout=%s:fill=white" % (
        len(parts), layout)
    subprocess.run(["ffmpeg", "-v", "error", "-y", *args, "-filter_complex", chain, "-frames:v", "1", out],
                   check=True, stdin=subprocess.DEVNULL, timeout=60)
    c.shots.append(out)
    c.eyes("tooltips, row by row: Arrow (A), Rectangle (R), Line (L), Oval (O), Pen (P), Highlighter: Shift draws "
           "a straight line (H), Text (T), Arrow with text … (C), Numbered marker … (N), Blur (B), Crop (X), "
           "Resize picture")


@case("EDIT-36", timeout=300)
def edit36(c):
    ed = start(c)
    before = c.clip_hash()
    type_text(c, ed, (80, 60), "type", "rotbx")
    time.sleep(1.5)
    c.ok("tool stays Text while typing", is_blue_button(c.screen(), ed.pos("text")))
    c.key("return")
    c.clip_changed(before)
    ed.click("name")
    time.sleep(1.5)
    c.input("key", "cmd+a", "type", "abc")
    time.sleep(1.5)
    ed.park()
    img = c.shot("typed into the text and the name")
    c.ok("tool stays Text", is_blue_button(img, ed.pos("text")))
    c.eyes("the text reads rotbx, the file name reads abc")


@case("EDIT-37")
def edit37(c):
    ed = start(c)
    c.key("a")
    img = ed.draw((60, 60), (300, 180))
    time.sleep(2)
    img = c.clip()
    c.ok("clipboard picture holds the arrow", red_near(img, (180, 120), 20) > 0, "%d red" % images.red(img))
    c.eq("size", "%dx%d" % img.size, "1001x521")
    ed.park()
    c.shot("after the edit")
    c.eyes("status showed 'Updating the clipboard' and now 'On the clipboard' with 1001 × 521 "
           "(read from the clipboard, not through Preview)")


@case("EDIT-38")
def edit38(c):
    ed = start(c)
    ed.park()
    one = c.shot("on the clipboard")
    status = (ed.win["x"] + 250, ed.win["y"] + 33, ed.win["x"] + ed.win["w"] - 210, ed.win["y"] + 50)
    c.set_clip_text("something else")
    time.sleep(3)
    two = c.shot("after another app copied text")
    c.ok("status changes", images.differing(one, two, status) > 20)
    c.key("l")
    h = c.clip_hash()
    ed.drag((40, 60), (200, 60))
    img = c.clip_changed(h)
    c.ok("the next edit copies the picture again", red_near(img, (120, 60)) > 0)
    c.eyes("status reads 'Not on the clipboard' in the second picture")


def paste_shows_red(c):
    win = c.textedit_paste()
    img = c.shot("pasted into TextEdit")
    n = images.red(img, (win["x"], win["y"] + 60, win["x"] + win["w"], win["y"] + win["h"]))
    c.ok("paste into another app shows the shape", n > 100, "%d red points" % n)


@case("EDIT-39", timeout=300)
def edit39(c):
    ed = start(c)
    c.key("l")
    ed.draw((40, 60), (400, 60))
    stable_clip(c)
    c.key("cmd+c")
    c.no_window()
    c.ok("the editor closes", True)
    clip_red(c, "clipboard holds the picture with the shape", (220, 60))
    c.eq("files in save folder", c.files(), [])
    paste_shows_red(c)


def draw_line(c, ed, y=60):
    c.key("l")
    ed.draw((40, y), (400, y))
    return stable_clip(c)[0]


def movable(c, ed, y=60, label="the shape can be selected, moved and deleted"):
    """Move the line at y down by 40 points, then delete it."""
    h = stable_clip(c)[0]
    c.key("a")
    ed.drag((220, y), (220, y + 40))
    img = c.clip_changed(h)
    moved = red_near(img, (220, y)) == 0 and red_near(img, (220, y + 40)) > 0
    h = stable_clip(c)[0]
    c.key("delete")
    img = c.clip_changed(h)
    return c.ok(label, moved and images.red(img) == 0, "moved %s, red after Delete %d" % (moved, images.red(img)))


def line_shown(c, ed, y=60):
    img = c.settle()
    x, sy = ed.screen(220, y)
    return images.red(img, (x - 10, sy - 6, x + 10, sy + 6)) > 0


@case("EDIT-40", timeout=300)
def edit40(c):
    ed = start(c)
    draw_line(c, ed)
    ed.park()
    c.shot("before closing")
    c.key("cmd+w")
    c.no_window()
    ed = latest(c)
    c.ok("the same picture with the shape opens", line_shown(c, ed))
    c.shot("Open Latest Image")
    movable(c, ed)
    c.eyes("same file name in both pictures")


def close_button(c):
    win = c.app_window()
    c.click(win["x"] + 26, win["y"] + 29)


@case("EDIT-41", timeout=420)
def edit41(c):
    ed = start(c)
    crop_frame(c, ed, (20, 20), (460, 220))
    h = c.clip_hash()
    c.key("return")
    img = c.clip_changed(h)
    size = img.size
    time.sleep(2)
    ed = ui.Editor(c, c.app_window(), SAND)
    draw_line(c, ed)
    close_button(c)
    c.no_window()
    c.stop_app()
    c.launch()
    ed = latest(c)
    shown = (ed.pic[2] - ed.pic[0], ed.pic[3] - ed.pic[1])
    c.ok("cropped picture is back", abs(shown[0] - size[0] // 2) <= 3 and abs(shown[1] - size[1] // 2) <= 3,
         "%dx%d points" % shown)
    c.ok("with the shape", line_shown(c, ed))
    movable(c, ed, label="movable")


@case("EDIT-42", timeout=360)
def edit42(c):
    ed = start(c)
    draw_line(c, ed)
    c.key("cmd+w")
    c.no_window()
    c.capture((720, 240, 920, 360))
    c.key("cmd+w")
    c.no_window()
    ed = latest(c, (40, 90, 210))
    c.shot("Open Latest Image")
    c.ok("the new screenshot opens", abs((ed.pic[2] - ed.pic[0]) - 200) <= 3)
    img = c.settle()
    c.ok("the old edit is gone", images.red(img, ed.picture_area()) == 0)


@case("EDIT-43", timeout=360)
def edit43(c):
    ed = start(c)
    draw_line(c, ed)
    ed.menu("quit")
    quit_app(c)
    c.may_quit = False
    c.launch()
    ed = latest(c)
    c.ok("the picture with the shape is back", line_shown(c, ed))
    movable(c, ed)


@case("EDIT-44", timeout=480)
def edit44(c):
    ed = start(c)
    draw_line(c, ed)

    def editor_of(width):
        """The editor once its picture is `width` points wide (it changes in the same window)."""
        end = time.time() + 20
        while True:
            time.sleep(2)
            found = c.window_editor(SAND, "editor with a picture %d points wide" % width)
            if abs((found.pic[2] - found.pic[0]) - width) <= 3 or time.time() > end:
                return found

    def open_test():
        ed.menu("open_picture")
        common.panel_open(c, common.test_file("test.png"))
        return editor_of(792)

    ed = open_test()
    shown = line_shown(c, ed)
    c.ok("test.png opens without a question", abs((ed.pic[2] - ed.pic[0]) - 792) <= 3 and not shown,
         "picture %s, line at 60 %s" % (ed.pic, shown))
    c.key("cmd+w")
    c.no_window()
    ed = latest(c)
    c.ok("latest is the first picture with its shape", abs((ed.pic[2] - ed.pic[0]) - 500) <= 3
         and line_shown(c, ed))
    ed = open_test()
    draw_line(c, ed, 200)
    common.tray(c, "latest")
    ed = editor_of(500)
    c.ok("with test.png edited, latest swaps", abs((ed.pic[2] - ed.pic[0]) - 500) <= 3 and line_shown(c, ed),
         "%d points wide" % (ed.pic[2] - ed.pic[0]))
    common.tray(c, "latest")
    ed = editor_of(792)
    shown = line_shown(c, ed, 200)
    c.ok("and back", abs((ed.pic[2] - ed.pic[0]) - 792) <= 3 and shown, "picture %s, line at 200 %s" % (ed.pic, shown))


@case("EDIT-45")
def edit45(c):
    ed = start(c)
    ed.click("camera")
    time.sleep(2)
    c.shot("camera menu")
    c.click(ed.win["x"] + 250, ed.win["y"] + ui.CAMERA["area"])
    c.wait("capture overlay", c.overlay, 25)
    time.sleep(2)
    c.ok("Capture Area closes the editor and starts a capture", c.overlay() is not None and not c.app_windows())
    c.key("escape")
    c.eyes("menu: Capture Area, Capture Previous Area, Capture Full Screen, Capture Window, Timed Capture (5 s), "
           "Record Video, separator, Open Picture…, Open from Clipboard, Open Latest Image, with keys; "
           "tooltip 'New capture' not hovered")


@case("EDIT-46")
def edit46(c):
    ed = start(c)
    ed.click("more")
    time.sleep(2)
    c.shot("… menu")
    c.key("escape")
    c.eyes("Save As…, Open in Preview, Close (⌘W), separator, Open Picture…, Open Saved Snaps Folder, Settings…, "
           "separator, Quit DyoSnap; no 'Show in Finder', no 'Copy File Path'")


@case("EDIT-47")
def edit47(c):
    ed = start(c)
    type_text(c, ed, (80, 60), "type", "abc", "wait", 0.5, "key", "cmd+s")
    path = c.wait_file(SAVE, SNAP_NAME + r"\.png")
    img = c.picture(path)
    c.ok("the saved file holds the text", images.red(img) > 100, "%d red pixels" % images.red(img))
    c.keep(c.vm.get(path), "saved.png")
    c.shots.append(os.path.join(c.env.out, "%s-macos-saved.png" % c.id))
    c.eyes("the text in the saved file reads abc")


@case("EDIT-48", timeout=480)
def edit48(c):
    for mode in ("OpenEditor", "CopyOnly"):
        if mode == "OpenEditor":
            ed = start(c)
        else:
            c.open({"after_capture": mode})
            c.open_overlay()
            c.drag_overlay(*AREA)
            c.wait("picture on the clipboard", c.clip_is_image, 15)
            ed = latest(c)
        draw_line(c, ed)
        c.set_marker()
        c.open_overlay()
        c.drag_overlay(720, 240, 920, 360)
        c.wait("the new capture (%s)" % mode, c.clip_is_image, 15)
        if mode == "OpenEditor":
            c.wait_window()
            c.key("cmd+w")
        c.no_window()
        ed = latest(c, (40, 90, 210))
        c.ok("%s: latest is the new capture" % mode, abs((ed.pic[2] - ed.pic[0]) - 200) <= 3
             and images.red(c.settle(), ed.picture_area()) == 0)


@case("EDIT-49", timeout=420)
def edit49(c):
    ed = start(c)
    draw_line(c, ed)
    c.start_recording()
    time.sleep(3)
    c.stop_recording()
    c.key("cmd+w")
    c.no_window()
    ed = latest(c)
    c.ok("the picture with its shape is back", line_shown(c, ed))


@case("EDIT-50", timeout=480)
def edit50(c):
    ed = start(c)
    draw_line(c, ed)
    for name, leave in (("menu bar Quit", lambda: common.tray(c, "quit")), ("Command-Q", lambda: c.key("cmd+q"))):
        leave()
        took = quit_app(c)
        c.ok("%s quits without delay" % name, took < 5, "%.1f s" % took)
        c.may_quit = False
        c.launch()
        ed = latest(c)
        c.ok("%s: the picture with its shape is back" % name, line_shown(c, ed))


def large_picture(c):
    path = "%s/large.png" % FILES
    c.vm.sh('osascript -l JavaScript "$G/guest/picture.js" "%s"' % path)
    return path


@case("EDIT-51", timeout=480)
def edit51(c):
    c.open()
    path = large_picture(c)
    ed = common.open_picture(c, path, SAND)
    original = c.picture(path)
    width = ed.pic[2] - ed.pic[0]
    scale = width / float(original.width)  # points per file pixel at this zoom

    def p(x, y):
        return int(x * scale), int(y * scale)

    # headline, face, small word, paragraph; in file pixels
    areas = [(190, 110, 1900, 260), (1890, 290, 2310, 810), (190, 370, 300, 420), (190, 550, 1500, 960)]
    c.key("b")
    for a in areas:
        before = c.clip_hash()
        ed.drag(p(a[0], a[1]), p(a[2], a[3]))
        c.clip_changed(before, 30)
    stable_clip(c, quiet=4, timeout=60)
    blurred = c.clip()
    ed.park()
    c.shot("blurred areas in the editor")

    def outside(a, b):
        n = 0
        for (y, ra), (_, rb) in zip(a.rows(), b.rows()):
            if y % 4 or ra == rb:
                continue
            for x in range(0, a.width, 2):
                i = 3 * x
                if abs(ra[i] - rb[i]) > 16 and not any(q[0] - 30 <= x <= q[2] + 30 and q[1] - 30 <= y <= q[3] + 30
                                                       for q in areas):
                    n += 1
        return n

    c.eq("nothing outside the areas changes (sampled pixels)", outside(original, blurred), 0)
    c.key("cmd+s")
    saved = c.wait_file(SAVE, None, 30)
    stored = c.picture(saved)
    c.ok("saved file and clipboard look the same", images.differing(blurred, stored) == 0,
         "%d pixels differ" % images.differing(blurred, stored))

    def one_area_large():
        ed2 = common.open_picture(c, path, SAND)
        c.key("b")
        before = c.clip_hash()
        ed2.drag(p(20, 20), p(2580, 1200))
        c.clip_changed(before, 30)
        stable_clip(c, quiet=4, timeout=60)

    c.set_marker()
    one_area_large()
    c.keep(c.vm.get(saved), "saved.png")
    c.keep(c.clip_bytes(), "one-large-area.png")
    for name in ("saved.png", "one-large-area.png"):
        c.shots.append(os.path.join(c.env.out, "%s-macos-%s" % (c.id, name)))
    c.eyes("at 100 % no letter, number or face can be made out in saved.png and one-large-area.png; small areas "
           "still look blurred, not like one flat box")


def copy_in_textedit(c, text, ed):
    """Copy text in TextEdit, as a user would, then bring the editor to the front again."""
    c.vm.sh('printf "%s" > "$G/copy.txt"; open -F -a TextEdit "$G/copy.txt"' % text)
    c.cleanup(lambda: c.vm.sh("pkill -x TextEdit; true"))
    c.wait("TextEdit window", lambda: any(w["owner"] == "TextEdit" for w in c.vm.windows()), 15)
    time.sleep(2)
    c.key("cmd+a", "cmd+c")
    time.sleep(1)
    c.vm.sh("pkill -x TextEdit; true")
    time.sleep(2)
    c.click(ed.win["x"] + ed.win["w"] - 240, ed.win["y"] + 12)  # an empty part of the top bar
    time.sleep(1.5)


@case("EDIT-52", timeout=420)
def edit52(c):
    c.open()
    ed = common.open_picture(c, "test.png", SAND)
    copy_in_textedit(c, r"WWWW one\nWWWW two", ed)
    c.eq("copied in TextEdit", c.clip_text(), "WWWW one\nWWWW two")
    c.key("t")
    ed.tap(40, 30)
    time.sleep(1)
    c.input("key", "cmd+v", "wait", 1.5, "key", "return")
    c.wait("the pasted text on the clipboard", c.clip_is_image, 20)
    img = stable_clip(c)[1]
    box = images.red_bbox(img)  # test.png has one pixel per point
    c.ok("both lines are on the picture", box and box[3] - box[1] >= 30 and box[2] - box[0] >= 90, "%s" % (box,))
    ed.park()
    c.shot("pasted text")
    copy_in_textedit(c, "pasted-name", ed)
    ed.click("name")
    time.sleep(1.5)
    c.shot("name field")
    c.input("key", "cmd+a", "key", "cmd+v", "wait", 1, "key", "return", "wait", 1, "key", "cmd+s")
    c.wait_file(SAVE, None, 20)
    c.eq("the name field takes the pasted text", c.files(), ["pasted-name.png"])
    c.eyes("the text on the picture reads 'WWWW one' and 'WWWW two'")


@case("EDIT-53", timeout=360)
def edit53(c):
    ed = start(c)
    draw_line(c, ed)
    before = view(c, ed)
    for label, put in (("text", lambda: c.set_clip_text("some text")),
                       ("a picture", lambda: c.set_clip_image(common.test_file("other.png")))):
        put()
        c.key("cmd+v")
        time.sleep(4)
        now = view(c, ed)
        c.ok("Command-V with %s does nothing" % label, len(c.app_windows()) == 1 and images.differing(
            before, now) == 0 and is_blue_button(c.screen(), ed.pos("line")),
             "%d points changed, %d windows" % (images.differing(before, now), len(c.app_windows())))
    c.shot("after both")
    c.key("cmd+c")
    c.no_window()
    c.wait("picture on the clipboard", c.clip_is_image, 10)
    img = c.clip()
    c.ok("Command-C closes and copies the edited picture", img.size == (1001, 521) and red_near(img, (220, 60)) > 0,
         "%dx%d" % img.size)


@case("EDIT-54", timeout=360)
def edit54(c):
    ed = start(c)
    type_text(c, ed, (80, 60), "type", "abc", "wait", 0.5, "key", "cmd+a", "key", "cmd+c")
    time.sleep(2)
    c.eq("copied from the text box", c.clip_text(), "abc")
    c.ok("the editor stays open", c.app_window() is not None)
    c.input("key", "cmd+a", "key", "cmd+x", "wait", 1.5, "key", "cmd+v", "wait", 1.5, "key", "return")
    c.wait("picture on the clipboard again", c.clip_is_image, 20)
    img = stable_clip(c)[1]
    box = red_box(img)
    c.ok("text is on the picture", box and box[2] - box[0] >= 20, "%s" % (box,))
    ed.park()
    c.shot("after Enter")
    c.eyes("the picture reads abc")
