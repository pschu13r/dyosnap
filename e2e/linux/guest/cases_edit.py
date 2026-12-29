"""EDIT: the editor. Most checks read the picture on the clipboard, which follows every edit.
Coordinates given to Editor methods are pixels of the picture (the default one is 501 x 241)."""
import os
import time

import images
import ui
from common import home_window
from framework import AREA, BLUE, GREEN, SAND, SNAP_NAME, Stop, case

TEXT_AREA = (40, 34, 760, 214)  # the two text lines of the test picture
GREEN_AREA = (1100, 260, 1600, 500)
CLOSE = {"gnome": (20, 17), "kde": (14, 14)}  # the window's close button, from its top right


def red_near(img, point, r=16):
    x, y = point
    return images.red(img, (max(0, x - r), max(0, y - r), min(img.width, x + r), min(img.height, y + r)))


def is_blue_button(img, pos):
    """A selected tool button is filled with the accent blue."""
    r, g, b = images.pixel(img, pos[0] - 13, pos[1])
    return b > 190 and r < 110


def stable_clip(c, quiet=1.5, timeout=20):
    """The clipboard picture once it stopped changing: (hash, picture)."""
    end = time.time() + timeout
    last, since = c.clip_hash(), time.time()
    while time.time() - since < quiet and time.time() < end:
        time.sleep(0.3)
        now = c.clip_hash()
        if now != last:
            last, since = now, time.time()
    return last, c.clip()


def view(c, ed):
    """What the editor shows of the picture, pointer parked."""
    ed.park()
    return c.settle().crop(ed.picture_area())


def window_crop(c, win, box):
    """Part of the window; box = (left, top, right, bottom) from the middle / content top."""
    cx, top = win["x"] + win["w"] // 2, win["y"] + ui.TITLE[c.be.name]
    return c.screen().crop((cx + box[0], top + box[1], cx + box[2], top + box[3]))


def close_button(c, win):
    dx, dy = CLOSE[c.be.name]
    c.be.click(win["x"] + win["w"] - dx, win["y"] + dy)


def text_editor(c):
    """Editor of an area with text; the picture position follows from its lower left corner."""
    win = c.capture(TEXT_AREA)
    size = c.clip().size
    ed = ui.Editor(c, win)
    box = ed.find(BLUE)
    ed.pic = (box[0], box[3] - size[1], box[0] + size[0], box[3])
    return ed


def reopened(c, colour=BLUE, what="reopened editor"):
    return c.window_editor(colour, what)


def latest(c, colour=BLUE):
    c.be.key("Super", "Shift", "e")
    return reopened(c, colour, "Open Latest Image")


@case("EDIT-01")
def edit01(c):
    c.open()
    ed = c.editor()
    ed.park()
    img = c.shot("fresh editor")
    c.eq("windows", len(c.windows()), 1)
    c.ok("arrow tool selected (blue)", is_blue_button(img, ed.pos("arrow")))
    x, y = ed.pos("colour")
    r, g, b = images.pixel(img, x - 8, y)
    c.ok("colour is red", r > 200 and g < 90, images.hexa((r, g, b)))
    size = c.clip().size
    c.eyes("top bar: grey undo/redo, camera, name 'Snap YYYY-MM-DD HH-MM-SS' with chip PNG, "
           "'On the clipboard · %d × %d · N%%', Save, Copy, …" % size)


def two_points(c, tool, label, check_head=False):
    c.open()
    ed = c.editor()
    c.be.key(ui.TOOL_KEYS[tool])
    a, b = (100, 190), (380, 50)
    img = ed.draw(a, b)
    ed.park()
    c.shot(label)
    box = images.red_bbox(img)
    want = (a[0], b[1], b[0], a[1])
    good = box is not None and all(abs(box[i] - want[i]) <= 24 for i in range(4))
    c.ok("red %s from start to release point" % tool, good, "%s (drag %s-%s)" % (box, a, b))
    mid = ((a[0] + b[0]) // 2, (a[1] + b[1]) // 2)
    c.ok("straight through the middle", red_near(img, mid, 4) > 3)
    if check_head:
        head, tail = red_near(img, b, 24), red_near(img, a, 24)
        c.ok("head at the release point", head > 1.5 * tail, "%d px there, %d px at the start" % (head, tail))


@case("EDIT-02")
def edit02(c):
    two_points(c, "arrow", "arrow", check_head=True)
    c.eyes("a handle at each end")


@case("EDIT-03")
def edit03(c):
    two_points(c, "line", "line")
    c.eyes("a handle at each end")


def outline(img, box, inset=2):
    """Red pixels at the middle of each edge, at the corners and in the middle of a box."""
    x1, y1, x2, y2 = box
    mx, my = (x1 + x2) // 2, (y1 + y2) // 2
    edges = [red_near(img, p, 5) > 3 for p in ((mx, y1 + inset), (mx, y2 - inset), (x1 + inset, my), (x2 - inset, my))]
    corners = [red_near(img, p, 6) > 3 for p in ((x1, y1), (x2, y1), (x1, y2), (x2, y2))]
    return edges, corners, red_near(img, (mx, my), 6)


def two_boxes(c, tool):
    c.open()
    ed = c.editor()
    c.be.key(ui.TOOL_KEYS[tool])
    one = ed.draw((40, 50), (190, 140))
    first = images.red_bbox(one)
    two = ed.draw((250, 40), (440, 130), hold=("Shift",))
    second = images.red_bbox(two, (220, 0, two.width, two.height))
    ed.park()
    c.shot("first plain, second with Shift")
    if not first or not second:
        raise Stop("shape missing: %s %s" % (first, second))
    w, h = first[2] - first[0], first[3] - first[1]
    c.ok("first box follows the drag", abs(w - 150) <= 8 and abs(h - 90) <= 8, "%dx%d" % (w, h))
    sw, sh = second[2] - second[0], second[3] - second[1]
    c.ok("with Shift width = height", abs(sw - sh) <= 3, "%dx%d" % (sw, sh))
    return two, first, second


@case("EDIT-04")
def edit04(c):
    img, first, second = two_boxes(c, "rect")
    edges, corners, middle = outline(img, first)
    c.ok("rectangle outline", all(edges) and all(corners) and middle == 0)
    c.eyes("dashed frame with 4 handles around the square")


@case("EDIT-05")
def edit05(c):
    img, first, second = two_boxes(c, "oval")
    for label, box in (("oval", first), ("circle", second)):
        edges, corners, middle = outline(img, box)
        c.ok("%s is round" % label, all(edges) and not any(corners) and middle == 0)


@case("EDIT-06")
def edit06(c):
    c.open()
    ed = c.editor()
    c.be.key("p")
    points = [(60, 180), (140, 60), (220, 170), (300, 70), (380, 160)]
    before = c.clip_hash()
    c.be.move(*ed.screen(*points[0]))
    c.be.down()
    for a, b in zip(points, points[1:]):
        for i in range(1, 7):
            c.be.move(*ed.screen(a[0] + (b[0] - a[0]) * i // 6, a[1] + (b[1] - a[1]) * i // 6))
    c.be.up()
    img = c.clip_changed(before)
    c.shot("freehand curve")
    mids = [((a[0] + b[0]) // 2, (a[1] + b[1]) // 2) for a, b in zip(points, points[1:])]
    hit = sum(red_near(img, p, 7) > 3 for p in points + mids)
    c.ok("line follows the pointer", hit >= 8, "%d of 9 points on the line" % hit)
    count = images.red(img)
    ed.tap(450, 220)
    time.sleep(2.5)
    added = images.red(c.clip()) - count
    c.ok("a click without drag adds at most a dot", 0 <= added < 120, "%d red px added" % added)


@case("EDIT-07")
def edit07(c):
    c.open()
    ed = text_editor(c)
    base = c.clip()
    dark = images.bbox(base, (0, 0, 0), (0, 0, base.width, base.height), tol=60)
    if not dark:
        raise Stop("no dark text in the captured picture")
    c.be.key("h")
    ed.colour("yellow")
    y = dark[1] + 14
    img = ed.draw((dark[0], y), (dark[0] + 300, y))
    box = (dark[0], dark[1], dark[0] + 300, dark[1] + 30)
    changed = images.differing(base, img, box)
    c.ok("wide stroke", changed > 3000, "%d px changed" % changed)
    kept = images.kept(base.crop(box), img.crop(box), (0, 0, 0), 60, 90)
    c.ok("dark text stays dark under it", kept > 0.9, "%.0f%% of the dark pixels" % (100 * kept))
    low = base.height - 30
    before = c.clip_hash()
    c.be.key_down("Shift")
    c.be.move(*ed.screen(60, low))
    c.be.down()
    for p in ((130, low - 45), (200, low - 45), (300, low)):
        c.be.move(*ed.screen(*p))
    c.be.up()
    c.be.key_up("Shift")
    straight = c.clip_changed(before)
    bent = images.differing(img, straight, (120, low - 60, 210, low - 30))
    c.ok("with Shift one straight line", bent == 0, "%d px off the line" % bent)
    ed.park()
    c.shot("highlighter")
    c.eyes("see-through yellow, text readable")


@case("EDIT-08")
def edit08(c):
    c.open()
    ed = c.editor()
    c.be.key("t")
    before = c.clip_hash()
    c.act(lambda: ed.tap(150, 70), 0.5, ed.win)
    c.be.type("abc")
    c.be.key("Shift", "Return")
    c.be.type("def")
    c.be.key("Return")
    img = c.clip_changed(before)
    ed.park()
    c.shot("two lines of text")
    box = images.red_bbox(img)
    c.ok("red text where clicked", box is not None and abs(box[0] - 150) <= 20 and abs(box[1] - 70) <= 30, box)
    c.ok("two lines", box is not None and box[3] - box[1] > 30, box and "%d px high" % (box[3] - box[1]))
    c.eyes("letters read abc / def, dashed text box gone")


@case("EDIT-09")
def edit09(c):
    c.open()
    ed = c.editor()
    pristine = c.clip_hash()
    c.be.key("t")
    c.act(lambda: ed.tap(100, 80), 0.5, ed.win)
    c.be.type("xyz")
    img = ed.key_change("Escape")
    c.ok("Esc keeps the text", images.red(img) > 50 and len(c.windows()) == 1, "%d red px" % images.red(img))
    kept = c.clip_hash()
    c.act(lambda: ed.tap(300, 180), 0.5, ed.win)
    c.be.key("Return")
    time.sleep(2.5)
    c.ok("empty box adds nothing", c.clip_hash() == kept)
    ed.key_change("Control", "z")
    c.ok("one undo gives the plain picture", c.clip_hash() == pristine)


@case("EDIT-11")
def edit11(c):
    c.open()
    ed = c.editor()
    c.be.key("r")
    plain = ed.draw((350, 50), (450, 130))
    c.be.key("c")
    c.act(lambda: ed.drag((60, 200), (345, 95)), 0.5, ed.win)
    c.be.type("here")
    before = c.clip_hash()
    c.be.key("Return")
    img = c.clip_changed(before)
    ed.park()
    c.shot("arrow with text")
    start = images.differing(plain, img, (10, 160, 110, 235))
    tip = images.differing(plain, img, (310, 75, 350, 120))
    c.ok("text at the start point", start > 60, "%d px" % start)
    c.ok("arrow reaches the object", tip > 20, "%d px" % tip)
    c.eyes("text 'here' stands at the start, an arrow runs from it to the rectangle")


@case("EDIT-13")
def edit13(c):
    c.open()
    ed = c.editor()
    c.be.key("n")
    spots = [(90, 120), (250, 120), (410, 120)]
    for p in spots:
        before = c.clip_hash()
        ed.tap(*p)
        c.clip_changed(before)
    img = c.clip()
    ed.park()
    c.shot("markers")
    reds = [red_near(img, p, 20) for p in spots]
    whites = [images.count(img, (255, 255, 255), (x - 9, y - 9, x + 9, y + 9), 40) for x, y in spots]
    c.ok("red circles", min(reds) > 200, reds)
    c.ok("white number inside", min(whites) > 8, whites)
    c.eyes("numbers read 1, 2, 3")


@case("EDIT-14")
def edit14(c):
    c.open()
    ed = c.editor()
    c.be.key("n")
    for x in (80, 180, 280):
        before = c.clip_hash()
        ed.tap(x, 70)
        c.clip_changed(before)
    c.act(lambda: ed.tap(180, 70), 0.6, ed.win)
    img = ed.key_change("Delete")
    c.ok("marker 2 deleted", red_near(img, (180, 70), 16) == 0)
    before = c.clip_hash()
    ed.tap(180, 180)
    c.clip_changed(before)
    ed.colour("yellow")
    before = c.clip_hash()
    ed.tap(380, 180)
    c.clip_changed(before)
    ed.park()
    c.shot("markers")
    c.eyes("new red marker reads 4, the yellow one has a black number")


@case("EDIT-15")
def edit15(c):
    c.open()
    ed = text_editor(c)
    base = c.clip()
    dark = images.bbox(base, (0, 0, 0), tol=60)
    if not dark:
        raise Stop("no dark text in the captured picture")
    c.be.key("b")
    title = (dark[0] - 6, dark[1] - 6, min(base.width - 8, dark[0] + 560), dark[1] + 32)
    one = ed.draw(title[:2], title[2:])
    was, now = images.contrast(base, title), images.contrast(one, title)
    c.ok("title line loses its contrast", now < 0.6 * was, "contrast %d -> %d" % (was, now))
    c.act(lambda: c.be.key("Escape"), 0.5, ed.win)  # deselect, else a drag near the first area moves it
    # Over the second text line, below the first area.
    start = (dark[0] + 100, dark[1] + 40)
    two = ed.draw(start, (start[0] + 50, start[1] + 30), hold=("Shift",))
    c.ok("second area blurs too", images.differing(one, two) > 100)
    selected = view(c, ed)
    c.be.key("Escape")
    box = images.changed_box(selected, view(c, ed))
    w, h = (box[2] - box[0], box[3] - box[1]) if box else (0, 0)
    c.ok("second area (Shift) is square", box is not None and abs(w - h) <= 8, "frame %dx%d" % (w, h))
    kept = c.clip_hash()
    ed.colour("blue")
    time.sleep(2)
    c.ok("colour does not change a blur", c.clip_hash() == kept)
    ed.park()
    c.shot("blurred")
    zoom = two.crop((0, 0, two.width // 2, two.height))
    zoom = zoom.resize((zoom.width * 3, zoom.height * 3), 0)
    path = os.path.join(c.env.out, "%s-%s-zoom.png" % (c.id, c.be.name))
    zoom.save(path)
    c.shots.append(path)
    c.eyes("no letter readable in the blurred areas (zoomed picture)")


@case("EDIT-16")
def edit16(c):
    c.open()
    ed = c.editor()
    c.be.key("l")
    c.act(lambda: ed.click("colour"), 0.7, ed.win)
    ed.park()
    pop = c.shot("colour popover")
    cx = ed.pos("colour")[0]
    bottom = ed.win["y"] + ed.win["h"]
    swatches = [images.pixel(pop, cx + 40 * (i % 5), bottom - (175 if i < 5 else 135)) for i in range(10)]
    c.act(lambda: ed.click("colour"), 0.5, ed.win)
    good, drawn = [], []
    for i, name in enumerate(ui.SWATCHES):
        ed.colour(name)
        y = 14 + i * 23
        img = ed.draw((40, y), (460, y))
        drawn.append(images.pixel(img, 250, y))
        if all(abs(drawn[i][k] - swatches[i][k]) <= 30 for k in range(3)):
            good.append(name)
    ed.park()
    c.shot("10 lines")
    c.eq("lines in the swatch colour", len(good), 10)
    c.eq("different colours", len({tuple(v // 24 for v in d) for d in drawn}), 10)
    c.eyes("popover: 10 swatches and Custom…, blue ring on the current one; tooltips not checked")


def changed_height(a, b):
    box = images.changed_box(a, b)
    return box[3] - box[1] if box else 0


@case("EDIT-18")
def edit18(c):
    c.open()
    ed = c.editor()
    sizes = []
    for end, y in (("slider_left", 40), ("slider_right", 170)):
        x, sy = ed.pos(end)
        c.act(lambda: c.be.click(x + (2 if end == "slider_left" else -2), sy), 0.4, ed.win)
        c.be.key("l")
        plain = c.clip()
        line = ed.draw((30, y), (150, y))
        c.be.key("t")
        c.act(lambda: ed.tap(200, y - 14), 0.4, ed.win)
        c.be.type("ab")
        text = ed.key_change("Return")
        c.be.key("n")
        before = c.clip_hash()
        ed.tap(420, y + 10)
        marker = c.clip_changed(before)
        sizes.append((changed_height(plain, line), changed_height(line, text), changed_height(text, marker)))
    ed.park()
    c.shot("thin and thick")
    for i, name in enumerate(("line", "text", "marker")):
        thin, thick = sizes[0][i], sizes[1][i]
        c.ok("%s grows" % name, 0 < thin and thick > 1.4 * thin, "%d -> %d px high" % (thin, thick))


@case("EDIT-19")
def edit19(c):
    c.open()
    ed = c.editor()
    left, right = ed.pos("slider_left"), ed.pos("slider_right")

    def slide(a, b):
        c.be.drag(a[0], a[1], b[0], b[1], steps=25)
        return stable_clip(c)[0]

    c.be.key("r")
    ed.draw((120, 60), (380, 180))
    red = c.clip_hash()
    ed.colour("blue")
    blue = stable_clip(c)[0]
    c.ok("selected rectangle turns blue", blue != red and images.red(c.clip()) == 0)
    thick = slide((left[0] + 2, left[1]), (right[0] - 2, right[1]))
    c.ok("and thicker", thick != blue)
    ed.key_change("Control", "z")
    c.ok("first undo takes back the whole slider drag", stable_clip(c)[0] == blue)
    ed.key_change("Control", "z")
    c.ok("second undo takes back the colour", stable_clip(c)[0] == red)
    ed.key_change("Control", "Shift", "z")
    ed.key_change("Control", "Shift", "z")
    c.ok("redo both", stable_clip(c)[0] == thick)
    # select the rectangle again, if undo and redo dropped the selection
    c.act(lambda: ed.tap(121, 120), 0.5, ed.win)
    mid = ((left[0] + right[0]) // 2, left[1])
    first = slide((right[0] - 2, right[1]), mid)
    second = slide(mid, (left[0] + 2, left[1]))
    ed.key_change("Control", "z")
    c.ok("each of two drags changes the width", first != thick and second != first)
    c.ok("of two drags only the second is taken back", stable_clip(c)[0] == first)
    ed.park()
    c.shot("after undo")
    c.eyes("the custom colour picker drag (one undo step) is not checked")


@case("EDIT-20")
def edit20(c):
    path = os.path.join(c.env.files, "test.png")
    c.open()
    ed = c.editor()
    ed.colour("green")
    x, y = ed.pos("slider_right")
    c.be.click(x - 2, y)
    c.be.key("l")
    img = ed.draw((60, 60), (400, 60))
    colour = images.pixel(img, 200, 60)
    thick = images.count(img, colour, (200, 20, 201, 100), 25)
    time.sleep(1)
    c.may_quit = True
    c.be.tray_click("Quit")
    c.wait("DyoSnap gone", lambda: not c.running(), 10)
    c.launch(path, background=False)
    c.may_quit = False
    ed = c.window_editor(SAND)
    c.be.key("l")
    img = ed.draw((100, 500), (500, 500))
    ed.park()
    c.shot("after a restart")
    c.ok("still green", all(abs(images.pixel(img, 300, 500)[k] - colour[k]) < 20 for k in range(3))
         and colour[1] > colour[0] + 60, images.hexa(images.pixel(img, 300, 500)))
    now = images.count(img, colour, (300, 460, 301, 540), 25)
    c.ok("still wide", thick >= 8 and abs(now - thick) <= 2, "%d px, before %d px" % (now, thick))


@case("EDIT-21")
def edit21(c):
    c.open()
    ed = c.editor()
    c.be.key("r")
    ed.draw((40, 60), (180, 160))
    c.be.key("a")
    img = ed.draw((260, 180), (400, 80))
    rect = images.red_bbox(img, (0, 0, 220, 241))
    arrow = images.red_bbox(img, (230, 0, 501, 241))
    c.act(lambda: ed.tap(330, 130), 0.6, ed.win)
    c.shot("arrow clicked")
    img = ed.draw((330, 130), (370, 160))
    moved = images.red_bbox(img, (230, 0, 501, 241))
    c.ok("arrow moves", moved is not None and abs(moved[0] - arrow[0] - 40) <= 5 and abs(moved[1] - arrow[1] - 30) <= 5,
         "%s -> %s" % (arrow, moved))
    img = ed.draw((41, 110), (41, 140))
    now = images.red_bbox(img, (0, 0, 220, 241))
    c.ok("rectangle moves by its outline", now is not None and abs(now[1] - rect[1] - 30) <= 5,
         "%s -> %s" % (rect, now))
    held = now
    ed.drag((110, 140), (130, 150))  # inside the empty rectangle
    time.sleep(2)
    img = c.clip()
    x1, y1, x2, y2 = held
    edges, _, _ = outline(img, held)
    c.ok("inside of an empty rectangle is not a hit", all(edges))
    ed.park()
    c.shot("after moving")
    c.eyes("a click shows handles or a dashed frame")


@case("EDIT-22")
def edit22(c):
    c.open()
    ed = c.editor()
    c.be.key("r")
    ed.draw((120, 60), (300, 160))
    kept = c.clip_hash()
    selected = view(c, ed)
    c.be.key("Escape")
    plain = view(c, ed)
    c.ok("Esc removes the selection, editor stays", len(c.windows()) == 1 and images.differing(selected, plain) > 30)
    ed.tap(121, 110)
    again = view(c, ed)
    ed.tap(450, 210)
    cleared = view(c, ed)
    c.ok("selected by a click", images.differing(again, plain) > 30)
    c.ok("a click on an empty spot removes it", images.differing(cleared, plain) == 0)
    c.ok("shape stays", c.clip_hash() == kept)


@case("EDIT-24")
def edit24(c):
    c.open()
    ed = c.editor()
    pristine = c.clip_hash()
    c.be.key("r")
    ed.draw((40, 60), (180, 160))
    one = c.clip_hash()
    ed.draw((260, 60), (420, 160))
    ed.key_change("Delete")
    c.ok("Delete removes the selected shape", c.clip_hash() == one)
    c.act(lambda: ed.tap(41, 110), 0.6, ed.win)
    ed.key_change("BackSpace")
    c.ok("BackSpace removes the other", c.clip_hash() == pristine)


@case("EDIT-25")
def edit25(c):
    c.open()
    ed = c.editor()

    def button(name):
        ed.park()
        x, y = ed.pos(name)
        return c.settle().crop((x - 10, y - 10, x + 10, y + 10))

    grey_undo, grey_redo = button("undo"), button("redo")
    states = [c.clip_hash()]
    c.be.key("r")
    for x in (30, 190, 350):
        ed.draw((x, 70), (x + 110, 170))
        states.append(c.clip_hash())
    c.shot("3 shapes")
    for want in (2, 1, 0):
        ed.key_change("Control", "z")
        c.ok("Ctrl+Z -> %d shapes" % want, c.clip_hash() == states[want])
    c.ok("undo grey when empty", images.differing(button("undo"), grey_undo) == 0)
    c.ok("redo enabled", images.contrast(button("redo")) > 1.5 * images.contrast(grey_redo))
    for want in (1, 2):
        ed.key_change("Control", "Shift", "z")
        c.ok("Ctrl+Shift+Z -> %d shapes" % want, c.clip_hash() == states[want])
    for name, want in (("undo", 1), ("redo", 2), ("undo", 1)):
        before = c.clip_hash()
        ed.click(name)
        c.clip_changed(before)
        c.ok("%s button -> %d shapes" % (name, want), c.clip_hash() == states[want])
    ed.draw((200, 190), (300, 230))
    c.ok("a new shape disables redo", images.differing(button("redo"), grey_redo) == 0)
    c.shot("after undo, redo and a new shape")


@case("EDIT-26")
def edit26(c):
    c.open()
    ed = c.editor()
    c.be.key("n")
    spots = [(30 + 55 * (i % 9), 25 + 47 * (i // 9)) for i in range(45)]
    for p in spots[:5]:
        ed.tap(*p)
    five = stable_clip(c)[0]
    for p in spots[5:]:
        ed.tap(*p)
    full = stable_clip(c)[0]
    c.shot("45 markers")
    for _ in range(40):
        c.be.key("Control", "z")
    after = stable_clip(c)[0]
    c.ok("40 undo steps leave 5 markers", after == five and full != five)
    c.be.key("Control", "z")
    time.sleep(2)
    c.ok("no 41st step", c.clip_hash() == five)
    c.shot("after 40 undo")


@case("EDIT-27")
def edit27(c):
    c.open()
    ed = c.editor()
    arrow = images.red_bbox(ed.draw((150, 160), (300, 90)))
    c.be.key("x")
    ed.drag((100, 40), (400, 200))
    ed.park()
    c.settle()
    c.shot("crop frame")
    img = ed.key_change("Return")
    c.ok("picture has the frame's size", abs(img.width - 300) <= 2 and abs(img.height - 160) <= 2, "%dx%d" % img.size)
    now = images.red_bbox(img)
    c.ok("arrow in the right place", now is not None and abs(now[0] - (arrow[0] - 100)) <= 4
         and abs(now[1] - (arrow[1] - 40)) <= 4, "%s -> %s" % (arrow, now))
    ed.find(BLUE)
    c.be.key("a")  # the crop tool stays selected after Enter
    img = ed.draw((125, 85), (135, 100))
    moved = images.red_bbox(img)
    c.ok("arrow still movable", moved is not None and abs(moved[0] - now[0] - 10) <= 5
         and abs(moved[1] - now[1] - 15) <= 5, moved)
    ed.park()
    c.shot("cropped")
    c.eyes("outside of the frame dimmed, 'W × H' at the frame, status line shows the new size")


def crop_frame(c, ed, a=(100, 50), b=(350, 180)):
    c.be.key("x")
    c.act(lambda: ed.drag(a, b), 0.6, ed.win)


def crop_buttons(ed, a=(100, 50), b=(350, 180)):
    """Crop and Cancel sit below the middle of the frame, but inside the picture."""
    height = ed.pic[3] - ed.pic[1]
    x, y = ed.screen((a[0] + b[0]) // 2, min(b[1] + 29, height - 29))
    return (x - 59, y), (x + 57, y)


@case("EDIT-28")
def edit28(c):
    c.open()
    ed = c.editor()
    full = c.clip_hash()
    size = c.clip().size
    plain = view(c, ed)
    crop_frame(c, ed)
    c.shot("frame with Crop and Cancel")
    c.be.click(*crop_buttons(ed)[1])
    c.ok("Cancel removes the frame", images.differing(view(c, ed), plain) == 0)
    crop_frame(c, ed)
    c.be.key("Escape")
    c.ok("Esc removes the frame", images.differing(view(c, ed), plain) == 0 and len(c.windows()) == 1)
    c.ok("nothing changed", c.clip_hash() == full)
    crop_frame(c, ed)
    before = c.clip_hash()
    c.be.click(*crop_buttons(ed)[0])
    img = c.clip_changed(before)
    c.ok("Crop applies", img.width < size[0] - 100, "%dx%d" % img.size)
    ed.key_change("Control", "z")
    c.ok("undo restores the full picture", c.clip_hash() == full)


@case("EDIT-29")
def edit29(c):
    c.open()
    ed = c.editor()
    full = c.clip_hash()
    plain = view(c, ed)

    def gone(label, tool):
        now = view(c, ed)
        img = c.shot(label)
        c.ok("%s: no frame, no dimming" % label, images.differing(now, plain) == 0)
        c.ok("%s: %s button blue" % (label, tool), is_blue_button(img, ed.pos(tool)))

    c.be.key("x")
    ed.drag((200, 100), (202, 102))
    time.sleep(0.6)
    c.ok("tiny frame is dropped", images.differing(view(c, ed), plain) == 0)
    crop_frame(c, ed)
    c.be.key("a")
    gone("key A", "arrow")
    crop_frame(c, ed)
    c.be.key("t")
    c.be.key("Escape")
    gone("key T and Esc", "text")
    crop_frame(c, ed)
    ed.click("rect")
    gone("rectangle button", "rect")
    c.be.key("Return")
    time.sleep(2)
    c.ok("Enter crops nothing", c.clip_hash() == full)


def dialog_point(ed, dx, dy):
    """A point of the resize dialog, from the middle of the window content."""
    top = ed.win["y"] + ui.TITLE[ed.be.name]
    return ed.win["x"] + ed.win["w"] // 2 + dx, top + (ed.win["h"] - ui.TITLE[ed.be.name]) // 2 + dy


def resize(c, ed, preset_dx):
    c.act(lambda: ed.click("resize"), 0.8, ed.win)
    c.act(lambda: c.be.click(*dialog_point(ed, preset_dx, 51)), 0.4, ed.win)
    before = c.clip_hash()
    c.be.click(*dialog_point(ed, 104, 104))
    return c.clip_changed(before)


@case("EDIT-30")
def edit30(c):
    c.open()
    ed = c.editor()
    size = c.clip().size
    c.act(lambda: ed.click("resize"), 0.8, ed.win)
    ed.park()
    c.settle()
    c.shot("resize dialog")
    c.act(lambda: c.be.click(*dialog_point(ed, 0, 51)), 0.5, ed.win)  # 50%
    c.shot("50% chosen")
    before = c.clip_hash()
    c.be.click(*dialog_point(ed, 104, 104))
    img = c.clip_changed(before)
    c.ok("half the size", abs(img.width - size[0] / 2) <= 1 and abs(img.height - size[1] / 2) <= 1,
         "%dx%d of %dx%d" % (img.size + size))
    time.sleep(0.5)
    c.shot("after Resize")
    c.eyes("dialog 'Resize picture' with Width, Height, 'Keep proportions' on, 25/50/75%, Cancel, "
           "Resize; status line shows the new size")


@case("EDIT-31")
def edit31(c):
    c.open()
    ed = c.editor()
    w, h = c.clip().size

    def width(value):
        c.act(lambda: ed.click("resize"), 0.8, ed.win)
        c.be.click(*dialog_point(ed, 70, -75))
        c.be.key("Control", "a")
        c.be.type(value)

    full = c.clip_hash()
    width("300")
    before = c.clip_hash()
    c.be.key("Return")
    img = c.clip_changed(before)
    c.ok("Enter applies, height follows width", img.width == 300 and abs(img.height - 300 * h / w) <= 1,
         "%dx%d" % img.size)
    ed.key_change("Control", "z")
    c.act(lambda: ed.click("resize"), 0.8, ed.win)
    c.be.click(*dialog_point(ed, 120, 6))  # Keep proportions off
    time.sleep(0.3)
    c.be.click(*dialog_point(ed, 70, -34))
    c.be.key("Control", "a")
    c.be.type("100")
    before = c.clip_hash()
    c.be.key("Return")
    img = c.clip_changed(before)
    c.ok("switch off: only one value changes", img.size == (w, 100), "%dx%d" % img.size)
    ed.key_change("Control", "z")
    plain = view(c, ed)
    for label, close in (("Esc", lambda: c.be.key("Escape")),
                         ("Cancel", lambda: c.be.click(*dialog_point(ed, 21, 104))),
                         ("click outside", lambda: c.be.click(*dialog_point(ed, -300, 0)))):
        width("123")
        close()
        time.sleep(0.8)
        c.ok("%s closes without change" % label,
             images.differing(view(c, ed), plain) == 0 and c.clip_hash() == full)


@case("EDIT-32")
def edit32(c):
    c.open()
    ed = c.editor()
    size = c.clip().size
    c.be.key("r")
    ed.draw((120, 60), (300, 160))
    shaped = c.clip_hash()
    img = resize(c, ed, 96)  # 75%
    c.ok("75%", abs(img.width - size[0] * 0.75) <= 1, "%dx%d" % img.size)
    small = view(c, ed)
    ed.find(BLUE)
    ed.tap(91, 82)
    time.sleep(0.5)
    c.ok("shape is part of the picture", images.differing(view(c, ed), small) == 0)
    ed.key_change("Control", "z")
    c.ok("undo restores size", c.clip_hash() == shaped)
    ed.find(BLUE)
    img = ed.draw((121, 110), (141, 130))
    c.ok("and the movable shape", c.clip_hash() != shaped and abs(images.red_bbox(img)[0] - 140) <= 6,
         images.red_bbox(img))


@case("EDIT-33")
def edit33(c):
    c.open()
    ed = c.editor()

    def shown():
        ed.park()
        img = c.settle()
        box = images.bbox(img, BLUE, ed.picture_area())
        return box[2] - box[0]

    def bar():
        x, y = ed.pos("save")
        return c.screen().crop((x - 30, y - 14, x + 30, y + 14))

    fit, top = shown(), bar()
    c.be.key("Control", "+")
    one = shown()
    for _ in range(2):
        c.be.key("Control", "+")
    three = shown()
    c.shot("zoomed in")
    c.ok("interface keeps its size", images.differing(bar(), top) == 0)
    c.be.key("Control", "-")
    c.be.key("Control", "-")
    c.be.key("Control", "-")
    back = shown()
    c.be.key("Control", "+")
    c.be.key("Control", "-")
    c.ok("zoom rises and falls", fit < one <= three and back < three, "%d, %d, %d, %d px wide" % (fit, one, three, back))
    c.be.key("Control", "+")
    c.be.key("Control", "0")
    c.eq("Ctrl+0 fits again", shown(), fit)
    c.be.key("Control", "+")
    c.be.click(ed.win["x"] + ed.win["w"] // 2 + 40, ed.win["y"] + ui.TITLE[c.be.name] + 40)
    c.eq("click on the size fits", shown(), fit)


@case("EDIT-35")
def edit35(c):
    c.open()
    ed = c.editor()
    lit = []
    for tool, key in ui.TOOL_KEYS.items():
        c.be.key(key)
        ed.park()
        img = c.settle()
        if is_blue_button(img, ed.pos(tool)):
            lit.append(key.upper())
    c.eq("keys light their button", "".join(lit), "".join(k.upper() for k in ui.TOOL_KEYS.values()))
    c.eyes("tooltips are not checked")


@case("EDIT-37")
def edit37(c):
    c.open()
    ed = c.editor()
    before = c.clip_hash()
    ed.drag((100, 180), (380, 60))
    c.shot("right after drawing")
    img = c.clip_changed(before)
    time.sleep(1)
    ed.park()
    c.shot("a second later")
    c.ok("pasted picture has the arrow", images.red(img) > 300, "%d red px" % images.red(img))
    c.eq("pasted size", "%dx%d" % img.size, "501x241")
    c.eyes("status shows 'Updating the clipboard', then 'On the clipboard · 501 × 241'")


@case("EDIT-39")
def edit39(c):
    c.open()
    ed = c.editor()
    ed.draw((100, 180), (380, 60))
    c.set_marker()
    c.be.key("Control", "c")
    c.no_window()
    c.wait("picture on the clipboard", c.clip_is_image)
    img = c.clip()
    c.ok("editor closes", True)
    c.ok("clipboard holds the picture with the shape", images.red(img) > 300, "%dx%d, %d red px" % (img.size + (images.red(img),)))
    c.eq("files in save folder", c.files(), [])


def shape_is_live(c, ed, box):
    """The reopened rectangle can be selected, moved and deleted."""
    x, y = box[0] + 1, (box[1] + box[3]) // 2
    img = ed.draw((x, y), (x + 30, y + 10))
    now = images.red_bbox(img)
    c.ok("shape moves", now is not None and abs(now[0] - box[0] - 30) <= 6, "%s -> %s" % (box, now))
    img = ed.key_change("Delete")
    c.ok("shape deletes", images.red(img) == 0, "%d red px" % images.red(img))


def draw_rect(c, ed):
    c.be.key("r")
    return images.red_bbox(ed.draw((120, 60), (300, 160)))


def check_same_view(c, ed, plain, label="same picture and shape"):
    off = images.differing(view(c, ed), plain)
    c.ok(label, off is not None and off == 0, "%s pixels differ" % off)


@case("EDIT-40")
def edit40(c):
    c.open()
    ed = c.editor()
    box = draw_rect(c, ed)
    ed.park()
    c.settle()
    name = window_crop(c, ed.win, (-130, 8, 80, 34))
    c.be.key("Control", "w")
    c.no_window()
    c.home_menu("latest")
    c.until(lambda: not home_window(c), 1)  # the home window shows the picture too
    ed = reopened(c, BLUE, "Open Latest Image")
    ed.park()
    c.settle()
    off = images.differing(name, window_crop(c, ed.win, (-130, 8, 80, 34)))
    c.ok("same file name", off == 0, "%s pixels differ in the name" % off)
    c.shot("reopened")
    shape_is_live(c, ed, box)


@case("EDIT-41")
def edit41(c):
    c.open()
    ed = c.editor()
    crop_frame(c, ed, (60, 30), (450, 220))
    ed.key_change("Return")
    ed.find(BLUE)
    c.be.key("r")
    box = images.red_bbox(ed.draw((60, 40), (200, 120)))
    size, kept = c.clip().size, c.clip_hash()
    c.be.key("Escape")
    close_button(c, ed.win)
    c.no_window()
    time.sleep(0.5)
    c.restart()
    c.set_marker()
    latest(c)
    c.shot("reopened")
    ed = reopened(c)
    img = ed.draw((box[0] + 1, box[1] + 30), (box[0] + 31, box[1] + 30))
    c.eq("cropped size is back", "%dx%d" % img.size, "%dx%d" % size)
    c.ok("shape is movable", c.clip_hash() != kept and abs(images.red_bbox(img)[0] - box[0] - 30) <= 6)


@case("EDIT-42")
def edit42(c):
    c.open()
    ed = c.editor()
    draw_rect(c, ed)
    c.be.key("Control", "w")
    c.no_window()
    ed = c.editor(GREEN_AREA, GREEN)
    c.be.key("Control", "w")
    c.no_window()
    c.set_marker()
    ed = latest(c, GREEN)
    c.shot("Open Latest Image")
    img = c.screen().crop(ed.pic)
    c.ok("the new screenshot opens", images.red(img) == 0 and images.share(img, GREEN) > 0.99, "green, no shape")


def quit_and_reopen(c, how, label):
    c.open()
    ed = c.editor()
    box = draw_rect(c, ed)
    time.sleep(1)
    c.be.key("Escape")
    plain = view(c, ed)
    c.may_quit = True
    start = time.time()
    how(ed)
    c.wait("DyoSnap gone", lambda: not c.running(), 10)
    took = time.time() - start
    c.ok("%s quits" % label, took < 4, "%.1f s" % took)
    c.launch()
    c.may_quit = False
    ed = latest(c)
    c.shot("after quit and restart")
    check_same_view(c, ed, plain)
    shape_is_live(c, ed, box)


@case("EDIT-43")
def edit43(c):
    quit_and_reopen(c, lambda ed: ed.menu("quit"), "Quit in the … menu")


@case("EDIT-45")
def edit45(c):
    c.open()
    ed = c.editor()
    c.act(lambda: ed.click("camera"), 0.8, ed.win)
    c.shot("camera menu")
    c.be.click(ed.win["x"] + 170, ed.win["y"] + ui.TITLE[c.be.name] + ui.CAMERA["area"])
    c.wait("capture overlay", c.overlay, 8)
    c.ok("Capture Area closes the editor and starts a capture", len(c.windows()) == 1)
    c.be.key("Escape")
    c.eyes("menu: Capture Area, Previous Area, Full Screen, Window, Timed (5 s), Record Video, "
           "separator, Open Picture…, from Clipboard, Latest Image, each with its key")


@case("EDIT-46")
def edit46(c):
    c.open()
    ed = c.editor()
    c.act(lambda: ed.click("more"), 0.8, ed.win)
    c.shot("more menu")
    c.eyes("Save As…, Open in Default App, Close (Ctrl+W), separator, Open Picture…, Open Saved "
           "Snaps Folder, Settings… (Ctrl+,), separator, Quit DyoSnap; no Show in Files / Copy File Path")


@case("EDIT-47")
def edit47(c):
    c.open()
    ed = c.editor()
    c.be.key("t")
    c.act(lambda: ed.tap(150, 80), 0.5, ed.win)
    c.be.type("abc")
    c.be.key("Control", "s")
    path = c.wait_file(c.env.save)
    img = images.load(path)
    c.ok("saved file has the text", images.red(img) > 50, "%d red px" % images.red(img))
    c.keep(open(path, "rb").read(), "saved.png")
    c.shots.append(os.path.join(c.env.out, "%s-%s-saved.png" % (c.id, c.be.name)))
    c.eyes("saved picture reads abc")


@case("EDIT-48")
def edit48(c):
    for mode in ("OpenEditor", "CopyOnly"):
        c.open()
        ed = c.editor()
        draw_rect(c, ed)
        if mode == "CopyOnly":
            c.stop_app()
            data = c.settings()
            data["after_capture"] = mode
            c.write_settings(data)
            c.launch()
            latest(c)
        c.set_marker()
        c.open_overlay()
        c.be.drag(*GREEN_AREA)
        c.wait("picture on the clipboard", c.clip_is_image)
        if mode == "OpenEditor":
            c.wait_window()
            c.be.key("Control", "w")
        c.no_window()
        c.set_marker()
        ed = latest(c, GREEN)
        img = c.screen().crop(ed.pic)
        c.ok("%s: the new capture opens, not the edit" % mode, images.red(img) == 0 and images.share(img, GREEN) > 0.99)


@case("EDIT-49")
def edit49(c):
    c.open()
    ed = c.editor()
    box = draw_rect(c, ed)
    c.be.key("Escape")
    plain = view(c, ed)
    c.start_recording()
    time.sleep(3)
    win = c.stop_recording()
    close_button(c, win)
    c.no_window()
    ed = latest(c)
    c.shot("Open Latest Image after a recording")
    check_same_view(c, ed, plain, "picture with its shape is back")


@case("EDIT-50")
def edit50(c):
    quit_and_reopen(c, lambda ed: c.be.tray_click("Quit"), "tray Quit")


def offer_text(c, text):
    """Copy text "in another app"."""
    c.be.clip_set(text.encode(), "text/plain")
    time.sleep(0.8)


@case("EDIT-52")
def edit52(c):
    c.open()
    ed = c.editor()
    offer_text(c, "first line\nsecond line")
    c.be.key("t")
    c.act(lambda: ed.tap(120, 60), 0.5, ed.win)
    c.be.key("Control", "v")
    time.sleep(0.5)
    before = c.clip_hash()
    c.be.key("Return")
    img = c.clip_changed(before)
    box = images.red_bbox(img)
    c.ok("both lines on the picture", box is not None and box[3] - box[1] > 30 and box[2] - box[0] > 60, box)
    ed.park()
    c.shot("pasted text")
    offer_text(c, "pasted name")
    ed.click("name")
    time.sleep(0.4)
    c.be.key("Control", "a")
    c.be.key("Control", "v")
    time.sleep(0.4)
    c.be.key("Return")
    c.settle()
    c.shot("file name")
    c.be.key("Control", "s")
    path = c.wait_file(c.env.save)
    c.eq("file name field took the text", os.path.basename(path), "pasted name.png")
    c.eyes("the text on the picture reads 'first line' / 'second line'")


@case("EDIT-53")
def edit53(c):
    c.open()
    ed = c.editor()
    draw_rect(c, ed)
    c.be.key("Escape")
    plain = view(c, ed)
    img_data = open(os.path.join(c.env.files, "other.png"), "rb").read()
    for label, offer in (("text", lambda: offer_text(c, "some text")),
                         ("picture", lambda: (c.be.clip_set(img_data, "image/png"), time.sleep(0.8)))):
        offer()
        c.be.key("Control", "v")
        time.sleep(1)
        c.ok("Ctrl+V with %s does nothing" % label,
             len(c.windows()) == 1 and images.differing(view(c, ed), plain) == 0)
    c.set_marker()
    c.be.key("Control", "c")
    c.no_window()
    c.wait("picture on the clipboard", c.clip_is_image)
    c.ok("Ctrl+C closes, clipboard holds the edit", images.red(c.clip()) > 300)


@case("EDIT-54")
def edit54(c):
    c.open()
    ed = c.editor()
    c.be.key("t")
    c.act(lambda: ed.tap(150, 80), 0.5, ed.win)
    c.be.type("abc")
    c.be.key("Control", "a")
    c.be.key("Control", "c")
    time.sleep(1)
    c.eq("another program gets", c.be.clip_text(), "abc")
    c.ok("editor stays open", len(c.windows()) == 1)
    c.be.key("Control", "x")
    time.sleep(0.5)
    c.shot("after Ctrl+X")
    c.be.key("Control", "v")
    time.sleep(0.5)
    c.set_marker()
    c.be.key("Return")
    c.wait("picture on the clipboard", c.clip_is_image)
    img = c.clip()
    c.ok("picture on the clipboard again", images.red(img) > 50, "%d red px" % images.red(img))
    ed.park()
    c.shot("after Enter")
    c.eyes("after Ctrl+X the box is empty; after Enter abc is on the picture")


def double_click(c, ed, x, y):
    c.act(lambda: c.be.click(*ed.screen(x, y), times=2), 0.6, ed.win)


def replace_text(c, ed, box, text):
    """Double click the text in `box` and replace its content; returns the new picture."""
    before = c.clip_hash()
    double_click(c, ed, box[0] + 14, (box[1] + box[3]) // 2)
    c.be.key("Control", "a")
    if text:
        c.be.type(text)
    else:
        c.be.key("BackSpace")
    c.be.key("Return")
    return c.clip_changed(before)


@case("EDIT-10")
def edit10(c):
    c.open()
    ed = c.editor()
    pristine = c.clip_hash()
    c.be.key("t")
    c.act(lambda: ed.tap(100, 80), 0.5, ed.win)
    c.be.type("abc")
    img = ed.key_change("Return")
    box = images.red_bbox(img)
    img = replace_text(c, ed, box, "abcdefgh")
    new = images.red_bbox(img)
    c.ok("text changes in place", new is not None and abs(new[0] - box[0]) <= 3 and abs(new[1] - box[1]) <= 3
         and new[2] - new[0] > 1.8 * (box[2] - box[0]), "%s -> %s" % (box, new))
    ed.park()
    c.shot("changed text")
    replace_text(c, ed, new, "")
    c.ok("cleared text is removed", stable_clip(c)[0] == pristine)
    img = ed.key_change("Control", "z")
    c.ok("undo brings it back", images.red_bbox(img) == new, images.red_bbox(img))
    c.eyes("letters read abcdefgh")


@case("EDIT-12")
def edit12(c):
    c.open()
    ed = c.editor()
    c.be.key("c")
    c.act(lambda: ed.tap(300, 150), 0.6, ed.win)
    c.be.type("note")
    img = ed.key_change("Return")
    box = images.red_bbox(img)
    c.ok("arrow tip at the click, text up and left", abs(box[2] - 300) <= 10 and abs(box[3] - 150) <= 10
         and box[0] < 260 and box[1] < 115, box)
    ed.park()
    c.shot("arrow text")
    before = c.clip_hash()
    double_click(c, ed, box[0] + 16, box[1] + 10)
    c.be.key("Control", "a")
    c.be.type("changed")
    c.be.key("Return")
    img = c.clip_changed(before)
    ed.park()
    c.shot("text changed")
    c.ok("arrow stays", red_near(img, (296, 146), 12) > 10, "%d red px at the tip" % red_near(img, (296, 146), 12))
    c.eyes("text reads note, then changed")


@case("EDIT-23")
def edit23(c):
    c.open()
    ed = c.editor()
    ed.draw((60, 60), (200, 60))
    img = ed.draw((200, 60), (260, 120))
    c.ok("arrow end follows, start stays", red_near(img, (256, 118), 12) > 10 and red_near(img, (64, 60), 12) > 0
         and red_near(img, (200, 60), 6) == 0, images.red_bbox(img))
    c.be.key("Control", "a")
    c.be.key("Delete")
    c.until(lambda: images.red(c.clip()) == 0, 1.5)
    c.be.key("r")
    ed.draw((60, 40), (120, 80))
    img = ed.draw((120, 80), (180, 120))
    box = images.red_bbox(img)
    c.ok("rectangle corner follows, opposite stays",
         all(abs(a - b) <= 6 for a, b in zip(box, (60, 40, 180, 120))), box)
    img = ed.draw((180, 120), (200, 130), hold=("Shift",))
    box = images.red_bbox(img)
    c.ok("with Shift square", abs((box[2] - box[0]) - (box[3] - box[1])) <= 6,
         "%dx%d" % (box[2] - box[0], box[3] - box[1]))
    ed.park()
    c.shot("handles")
    c.eyes("oval and blur corners with Shift; text, pen, highlighter and markers have no handles")


@case("EDIT-36")
def edit36(c):
    c.open()
    ed = c.editor()
    c.be.key("t")
    c.act(lambda: ed.tap(100, 80), 0.5, ed.win)
    c.be.type("rotbx")
    img = ed.key_change("Return")
    ed.park()
    c.ok("text committed", images.red(img) > 100, "%d red px" % images.red(img))
    c.ok("tool stays text after typing rotbx", is_blue_button(c.settle(), ed.pos("text")))
    ed.click("name")
    time.sleep(0.5)
    c.be.type("abc")
    time.sleep(0.5)
    ed.park()
    c.ok("tool stays text after typing in the name", is_blue_button(c.settle(), ed.pos("text")))
    c.shot("name field")
    c.be.key("Return")
    time.sleep(0.5)
    c.be.key("Control", "s")
    c.no_window()
    names = c.files()
    c.ok("abc went into the name", len(names) == 1 and "abc" in names[0], ", ".join(names))
    c.eyes("the picture's text reads rotbx")


@case("EDIT-38")
def edit38(c):
    c.open()
    ed = c.editor()
    ed.draw((60, 60), (200, 60))
    c.set_marker()
    time.sleep(2.5)
    ed.park()
    c.shot("after copying elsewhere")
    c.eq("clipboard keeps the other text", c.clip_kind(), "marker")
    img = ed.draw((60, 120), (200, 120))
    c.ok("next edit copies the picture again", images.red(img) > 200, "%d red px" % images.red(img))
    c.eyes("status stays 'On the clipboard' in the picture")


@case("EDIT-44")
def edit44(c):
    test = os.path.join(c.env.files, "test.png")
    c.open()
    ed = c.editor()
    ed.draw((100, 190), (380, 50))
    ed.menu("open_picture")
    c.dialog()
    c.dialog_enter(test)
    other = c.window_editor(SAND, "test.png")
    c.shot("test.png")
    c.ok("test.png opens without a question", len(c.windows()) == 1)
    c.be.key("Control", "w")
    c.no_window()
    first = latest(c)
    img = c.shot("latest").crop(first.pic)
    c.ok("latest is the first picture with its shape", images.red(img) > 300, "%d red px" % images.red(img))
    first.menu("open_picture")
    c.dialog()
    c.dialog_enter(test)
    other = c.window_editor(SAND, "test.png")
    c.be.key("l")
    other.draw((100, 500), (600, 500))
    again = latest(c)
    c.ok("with test.png edited, latest swaps to the first", again.pic is not None)
    back = latest(c, SAND)
    img = c.shot("swapped back").crop(back.pic)
    c.ok("and back to test.png with its shape", images.red(img) > 500, "%d red px" % images.red(img))
