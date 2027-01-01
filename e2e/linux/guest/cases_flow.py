"""FLOW: the way most people use DyoSnap, in one run."""
import os
import re
import time

import images
from cases_edit import latest
from framework import BLUE, SNAP_NAME, case


def stable_clip(c, quiet=1.0, timeout=10):
    """The clipboard picture once it stopped changing."""
    end = time.time() + timeout
    last, since = c.clip_hash(), time.time()
    while time.time() - since < quiet and time.time() < end:
        time.sleep(0.2)
        now = c.clip_hash()
        if now != last:
            last, since = now, time.time()
    return c.clip()


@case("FLOW-01", timeout=200)
def flow01(c):
    c.open()
    ed = c.editor()  # shortcut, drag an area, the editor
    area = c.clip()
    c.ok("clipboard holds the area", area is not None and images.share(area, BLUE) >= 0.99
         and images.red(area) == 0, "%dx%d" % (area.size if area else (0, 0)))
    ed.draw((60, 60), (300, 180))  # the arrow is the tool at the start
    drawn = stable_clip(c)
    c.ok("clipboard holds the arrow", drawn is not None and images.red(drawn) > 200,
         "%d red pixels" % (images.red(drawn) if drawn else 0))
    c.be.key("Control", "s")
    path = c.wait_file(c.env.save)
    c.no_window(8)
    name = os.path.basename(path)
    c.ok("one file, named like a snap", re.fullmatch(SNAP_NAME + r"\.png", name) is not None
         and len(c.files()) == 1, name)
    saved = images.load(path)
    off = images.differing(saved, drawn) if saved and drawn else -1
    c.ok("file pixels equal the clipboard", off == 0, "%s pixels differ" % off)
    ed = latest(c)
    c.settle()
    img = c.shot("Open Latest Image")
    x, y = ed.screen(180, 120)
    c.ok("Open Latest Image shows the arrow", images.red(img, (x - 10, y - 6, x + 10, y + 6)) > 0)
