"""Where DyoSnap's buttons are. It has no accessibility tree, so the scripts click positions
relative to its windows. If a layout changes, change the numbers here.

Window positions: x from the left ('l'), the middle ('c') or the right ('r', counted back
from the right edge); y from the top of the window content (below the title bar) or, for the
tool pill, up from the bottom.
"""
import images

TITLE = {"gnome": 35, "kde": 28}  # height of the title bar

TOP = {  # editor and video window: top bar
    "undo": ("l", 35, 30), "redo": ("l", 71, 30), "camera": ("l", 120, 30),
    "name": ("c", -21, 22), "chip": ("c", 91, 22),
    "save": ("r", 173, 30), "copy": ("r", 95, 30), "more": ("r", 32, 30),
    "video_save": ("r", 198, 30),
}
PILL = {  # offsets from the middle, 32 px above the bottom
    "colour": -342, "slider_left": -271, "slider_right": -187, "arrow": -124, "rect": -84,
    "line": -44, "oval": -4, "pen": 36, "highlighter": 76, "text": 131, "arrowtext": 171,
    "marker": 211, "blur": 266, "crop": 306, "resize": 346,
}
TOOL_KEYS = {"arrow": "a", "rect": "r", "line": "l", "oval": "o", "pen": "p", "highlighter": "h",
             "text": "t", "arrowtext": "c", "marker": "n", "blur": "b", "crop": "x"}
SWATCHES = ["red", "orange", "yellow", "green", "blue", "purple", "pink", "white", "grey", "black"]
# The "…" menu of an unsaved picture (content y). A saved file has two more rows above the line.
MORE = {"save_as": 77, "open_default": 105, "close": 131, "open_picture": 172,
        "open_folder": 200, "settings": 228, "quit": 266}
MORE_SAVED = {"save_as": 77, "open_with": 105, "show_in_files": 133, "copy_path": 161}
CAMERA = {"area": 77, "previous": 105, "full": 133, "window": 161, "timed": 189, "record": 217,
          "open_picture": 255, "clipboard": 283, "latest": 311}
HOME = {  # home window, 980 px wide
    "more": ("r", 60, 31), "tile_area": ("l", 146, 183), "open_picture": ("l", 361, 310),
    "tile_full": ("l", 376, 183), "tile_window": ("l", 604, 183), "tile_record": ("l", 833, 183),
    "timed": ("l", 115, 311), "open_folder": ("r", 77, 365),
    "start_box": ("l", 47, 558), "start_label": ("l", 160, 558), "turn_on": ("r", 94, 385),
}
# Recent thumbnails, left to right (content coordinates).
THUMBS = [(90, 420), (395, 420), (700, 420)]
# Settings window (480 x 600): content coordinates. The Screenshots tab is longer than the window.
SETTINGS = {
    "general": (93, 42), "screenshots": (190, 42), "video": (289, 42), "about": (387, 42),
    "login": (426, 109), "start_window": (426, 148), "sound": (426, 188), "appearance": (403, 227),
    "appearance_light": (370, 294), "appearance_dark": (370, 322), "appearance_system": (370, 266),
    "template": (329, 304), "reopened": (426, 344), "reset": (416, 442),
    "after": (360, 109), "format": (411, 225), "folder": (404, 304), "add_folder": (401, 349), "autosave": (427, 394),
    "external": (385, 590), "external_choose": (357, 552),
    "fps": (400, 109), "quality": (400, 148), "save_as": (376, 188), "video_folder": (404, 265),
    "website": (98, 395), "updates": (212, 395), "report": (353, 395), "licenses": (240, 481),
}
# Home "…" menu: rows below the button (content y).
HOME_MORE = {"previous": 79, "open_picture": 118, "clipboard": 146, "latest": 174,
             "folder": 202, "settings": 241, "quit": 280}
# Record overlay with the default 75 % frame (screen positions).
RECORD = {"record": (851, 540), "options": (1103, 540), "full": (1647, 168), "pill": (1572, 166),
          "quality": (1085, 621)}
FRAME = (240, 135, 1680, 945)  # the default frame: 1440 x 810
# KDE's control bar, offsets inside its window.
BAR = {"timer": (30, 20), "collapse": (91, 20), "stop": (138, 20), "pause": (193, 20), "cancel": (246, 20)}


def at(desktop, win, anchor, dx, dy):
    base = {"l": win["x"], "c": win["x"] + win["w"] // 2, "r": win["x"] + win["w"]}[anchor]
    x = base - dx if anchor == "r" else base + dx
    return x, win["y"] + TITLE[desktop] + dy


class Editor:
    """The editor window and the picture in it (at 100 % zoom)."""

    def __init__(self, c, win, colour=None):
        self.c = c
        self.be = c.be
        self.win = win
        self.pic = None
        if colour is not None:
            self.find(colour)

    def find(self, colour, img=None):
        """Locate the picture by its background colour."""
        img = img or self.c.screen()
        box = images.bbox(img, colour, self.picture_area())
        if not box:
            from framework import Stop
            raise Stop("no picture of colour %s in the editor window" % images.hexa(colour))
        self.pic = box
        return box

    def picture_area(self):
        """The part of the window between the top bar and the tool pill."""
        w = self.win
        top = w["y"] + TITLE[self.be.name] + 60
        return (w["x"], top, w["x"] + w["w"], w["y"] + w["h"] - 64)

    def pos(self, name):
        if name in TOP:
            return at(self.be.name, self.win, *TOP[name])
        return (self.win["x"] + self.win["w"] // 2 + PILL[name],
                self.win["y"] + self.win["h"] - 32)

    def click(self, name):
        self.be.click(*self.pos(name))

    def park(self):
        """Move the pointer off the window, so that no hover or tooltip is in a picture."""
        self.be.move(20, 620)

    def screen(self, x, y):
        """Screen position of a picture pixel."""
        return (self.pic[0] + x, self.pic[1] + y)

    def drag(self, p1, p2, hold=()):
        self.be.drag(*self.screen(*p1), *self.screen(*p2), hold=hold)

    def draw(self, p1, p2, hold=()):
        """Drag on the picture and wait for the new picture on the clipboard."""
        before = self.c.clip_hash()
        self.drag(p1, p2, hold)
        return self.c.clip_changed(before)

    def tap(self, x, y):
        self.be.click(*self.screen(x, y))

    def key_change(self, *keys):
        """Press keys that change the picture; returns the new clipboard picture."""
        before = self.c.clip_hash()
        self.be.key(*keys)
        return self.c.clip_changed(before)

    def menu(self, row, saved=False):
        """Choose a row of the "…" menu."""
        self.c.act(lambda: self.click("more"), 0.6, self.win)
        self.be.click(self.win["x"] + self.win["w"] - 200,
                      self.win["y"] + TITLE[self.be.name] + (MORE_SAVED if saved else MORE)[row])

    def camera(self, row):
        self.c.act(lambda: self.click("camera"), 0.6, self.win)
        self.be.click(self.win["x"] + 170, self.win["y"] + TITLE[self.be.name] + CAMERA[row])

    def colour(self, name):
        """Pick a swatch of the colour popover."""
        self.c.act(lambda: self.click("colour"), 0.6, self.win)
        i = SWATCHES.index(name)
        cx, _ = self.pos("colour")
        swatch = (cx + 40 * (i % 5), self.win["y"] + self.win["h"] - (175 if i < 5 else 135))
        self.c.act(lambda: self.be.click(*swatch), 0.4, self.win)


class Video:
    """The video window: top bar as in the editor, play button and timeline at the bottom."""

    def __init__(self, c, win):
        self.c = c
        self.be = c.be
        self.win = win

    def pos(self, name):
        w = self.win
        bottom = w["y"] + w["h"] - 39
        if name == "play":
            return (w["x"] + 38, bottom)
        if name == "camera":
            return at(self.be.name, w, "l", 32, 30)
        if name == "name":
            return at(self.be.name, w, "c", -22, 30)
        if name == "save":
            return at(self.be.name, w, *TOP["video_save"])
        return at(self.be.name, w, *TOP[name])  # copy, more

    def click(self, name):
        self.be.click(*self.pos(name))

    def span(self):
        """Screen x of the start and the end of the timeline."""
        return self.win["x"] + 90, self.win["x"] + self.win["w"] - 158

    def line_x(self, share):
        x0, x1 = self.span()
        return int(x0 + (x1 - x0) * share)

    def line_y(self):
        return self.win["y"] + self.win["h"] - 39

    def playhead(self, img):
        """How far the red playhead is, 0 to 1; None if there is none."""
        import images
        x0, x1 = self.span()
        y = self.line_y() - 27
        box = images.red_bbox(img, (x0 - 12, y - 1, x1 + 12, y + 1))
        return None if not box else ((box[0] + box[2]) / 2 - x0) / (x1 - x0)

    def picture(self):
        """The part of the window that shows the video (without the pointer's bars)."""
        w = self.win
        return (w["x"] + 4, w["y"] + TITLE[self.be.name] + 72, w["x"] + w["w"] - 4, w["y"] + w["h"] - 80)

    def park(self):
        self.be.move(20, 620)
