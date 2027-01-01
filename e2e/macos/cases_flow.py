"""FLOW: the way most people use DyoSnap, in one run."""
import images
from cases_cap import SNAP_FILE, content, size_ok
from cases_edit import latest, red_near, stable_clip
from cases_file import closed
from framework import AREA_PIXELS, SAND, SAVE, case


@case("FLOW-01", timeout=300)
def flow01(c):
    c.open()
    ed = c.editor()  # shortcut, drag an area, the editor
    area = c.clip()
    size_ok(c, area, AREA_PIXELS, "clipboard picture")
    content(c, area, SAND, "clipboard holds the area")
    c.eq("no drawing yet", images.red(area), 0)
    ed.draw((60, 60), (300, 180))  # the arrow is the tool at the start
    _, drawn = stable_clip(c)
    c.ok("clipboard holds the arrow", red_near(drawn, (180, 120), 20) > 0, "%d red pixels" % images.red(drawn))
    c.key("cmd+s")
    closed(c)
    path = c.wait_file(SAVE, SNAP_FILE)
    c.eq("files in the save folder", len(c.files()), 1)
    off = images.differing(c.picture(path), drawn)
    c.ok("file pixels equal the clipboard", off == 0, "%d pixels differ" % off)
    ed = latest(c)
    img = c.settle()
    c.shot("Open Latest Image")
    x, y = ed.screen(180, 120)
    c.ok("Open Latest Image shows the arrow", images.red(img, (x - 10, y - 6, x + 10, y + 6)) > 0)
