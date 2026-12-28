"""Where DyoSnap's buttons are. It has no accessibility tree, so the scripts click positions
relative to its windows. If a layout changes, change the numbers here. All numbers are points
of the 1920 x 1200 guest screen.

Window positions: x from the left ('l'), the middle ('c') or the right ('r', counted back
from the right edge); y from the top of the window or, for the tool pill, up from the bottom.
"""

SCREEN = (1920, 1200)

TOP = {  # editor and video window: top bar
    "undo": ("l", 120, 29), "redo": ("l", 156, 29), "camera": ("l", 205, 29),
    "name": ("c", -22, 22), "chip": ("c", 96, 21),
    "save": ("r", 174, 29), "copy": ("r", 96, 29), "more": ("r", 33, 29),
    "video_camera": ("l", 117, 29), "video_save": ("r", 172, 29),
}
PILL = {  # offsets from the middle, 33 px above the bottom
    "colour": -342, "slider_left": -275, "slider_right": -182, "arrow": -126, "rect": -86,
    "line": -46, "oval": -6, "pen": 34, "highlighter": 74, "text": 129, "arrowtext": 169,
    "marker": 209, "blur": 264, "crop": 304, "resize": 344,
}
PILL_UP = 33
TOOL_KEYS = {"arrow": "a", "rect": "r", "line": "l", "oval": "o", "pen": "p", "highlighter": "h",
             "text": "t", "arrowtext": "c", "marker": "n", "blur": "b", "crop": "x"}
SWATCHES = ["red", "orange", "yellow", "green", "blue", "purple", "pink", "white", "grey", "black"]
# Rows of the menus below a button, from the window top. A saved file has two more rows in "…".
MORE = {"save_as": 77, "open_default": 105, "close": 133, "open_picture": 172,
        "open_folder": 200, "settings": 228, "quit": 267}
MORE_SAVED = {"save_as": 77, "open_with": 105, "show_in_files": 133, "copy_path": 161}
CAMERA = {"area": 77, "previous": 105, "full": 133, "window": 161, "timed": 189, "record": 217,
          "open_picture": 255, "clipboard": 283, "latest": 311}
# Buttons of "Resize picture", from the middle of the editor window.
RESIZE = {"width": (70, -74), "height": (70, -34), "keep": (120, 6), "50": (0, 51), "75": (95, 51),
          "cancel": (20, 104), "resize": (103, 104)}
# The menu bar icon and the rows of its menu (screen positions, while nothing records).
TRAY_ICON = (1675, 13)
TRAY = {"area": 48, "previous": 72, "full": 96, "record": 120, "open_picture": 155,
        "clipboard": 179, "latest": 203, "folder": 262, "settings": 297, "quit": 321}
TRAY_X = 1700
# Home window, 980 px wide.
HOME = {
    "more": ("r", 32, 30), "tile_area": ("l", 147, 223), "tile_full": ("l", 376, 223),
    "tile_window": ("l", 604, 223), "tile_record": ("l", 833, 223),
    "timed": ("l", 133, 343), "open_picture": ("l", 299, 343), "thumb": ("l", 185, 480),
    "start_box": ("l", 48, 589), "start_label": ("l", 150, 589),
}
# The three thumbnails under "Recent", newest first.
THUMBS = [("l", 185, 478), ("l", 490, 478), ("l", 795, 478)]
# The Settings window, 480 x 640: points inside it (src/prefs_view.rs). Rows are those of a tab
# that is not scrolled, except "key_area".
PREFS_SIZE = (480, 640)
PREFS_TABS = {"general": (93, 79), "screenshots": (191, 79), "video": (289, 79), "about": (387, 79)}
PREFS = {
    "close": (27, 27), "minimize": (50, 27), "zoom": (73, 27),
    # General
    "login": (427, 146), "start_window": (427, 186), "sound": (427, 225), "appearance": (420, 265),
    "appearance_system": (400, 303), "appearance_light": (400, 331), "appearance_dark": (400, 359),
    "reset": (416, 596),
    # Screenshots
    "save_folder": (405, 342), "add_folder": (402, 387), "autosave": (427, 432), "shrink": (427, 471),
    "copy_image": (427, 549), "copy_path": (427, 588),
    # Screenshots scrolled to its end, without extra folders
    "key_area": (420, 341),
    # Video
    "fps": (420, 146), "fps_30": (400, 269), "video_folder": (405, 303), "autosave_movies": (427, 342),
}
# Record overlay with the default 75 % frame (screen positions).
FRAME = (240, 150, 1680, 1050)
RECORD = {"record": (852, 600), "options": (1010, 600), "full": (1648, 182), "full_back": (1888, 32)}
# The open recording options below the panel, and the entries of the frame rate menu.
OPTIONS = {"rate": (1026, 649), "rate10": (998, 694), "rate60": (999, 806), "cursor": (1091, 759)}
# The Video tab, offsets inside the Settings window.
SETTINGS_VIDEO = (288, 78)
# The recording bar, offsets inside its window.
BAR = {"timer": (44, 22), "pause": (94, 22), "stop": (130, 22), "cancel": (166, 22)}


def at(win, anchor, dx, dy):
    base = {"l": win["x"], "c": win["x"] + win["w"] // 2, "r": win["x"] + win["w"]}[anchor]
    return (base - dx if anchor == "r" else base + dx), win["y"] + dy


class Editor:
    """The editor window and the picture in it (at 100 % zoom). Picture coordinates are
    points from the picture's top left corner: half of the file's pixels."""

    def __init__(self, c, win, colour=None):
        self.c = c
        self.win = win
        self.pic = None
        if colour is not None:
            self.find(colour)

    def find(self, colour, img=None):
        """Locate the picture by its background colour."""
        import images
        from framework import Stop
        img = img or self.c.screen()
        box = images.bbox(img, colour, self.picture_area())
        if not box:
            raise Stop("no picture of colour %s in the editor window" % images.hexa(colour))
        self.pic = box
        return box

    def picture_area(self):
        """The part of the window between the top bar and the tool pill."""
        w = self.win
        return (w["x"] + 4, w["y"] + 58, w["x"] + w["w"] - 4, w["y"] + w["h"] - 62)

    def pos(self, name):
        if name in TOP:
            return at(self.win, *TOP[name])
        return (self.win["x"] + self.win["w"] // 2 + PILL[name],
                self.win["y"] + self.win["h"] - PILL_UP)

    def click(self, name):
        self.c.click(*self.pos(name))

    def park(self):
        """Move the pointer off the window, so that no hover or tooltip is in a picture."""
        self.c.vm.input("move", 20, 620)

    def screen(self, x, y):
        """Screen position of a picture point."""
        return (self.pic[0] + x, self.pic[1] + y)

    def drag(self, p1, p2, hold=()):
        self.c.drag(*self.screen(*p1), *self.screen(*p2), hold=hold)

    def draw(self, p1, p2, hold=()):
        """Drag on the picture and wait for the new picture on the clipboard."""
        before = self.c.clip_hash()
        self.drag(p1, p2, hold)
        return self.c.clip_changed(before)

    def tap(self, x, y):
        self.c.click(*self.screen(x, y))

    def key_change(self, *keys):
        """Press keys that change the picture; returns the new clipboard picture."""
        before = self.c.clip_hash()
        self.c.key(*keys)
        return self.c.clip_changed(before)

    def menu(self, row, saved=False):
        """Choose a row of the "…" menu."""
        self.click("more")
        self.c.pause(1.5)
        self.c.click(self.win["x"] + self.win["w"] - 200, self.win["y"] + (MORE_SAVED if saved else MORE)[row])

    def camera(self, row):
        self.click("camera")
        self.c.pause(1.5)
        self.c.click(self.win["x"] + 250, self.win["y"] + CAMERA[row])

    def colour(self, name):
        """Pick a swatch of the colour popover."""
        self.click("colour")
        self.c.pause(1.5)
        i = SWATCHES.index(name)
        cx, _ = self.pos("colour")
        self.c.click(cx + 40 * (i % 5), self.win["y"] + self.win["h"] - (175 if i < 5 else 135))
        self.c.pause(1)


class Video:
    """The video window: top bar as in the editor, play button and timeline at the bottom."""

    def __init__(self, c, win):
        self.c = c
        self.win = win

    def pos(self, name):
        w = self.win
        bottom = w["y"] + w["h"] - 40
        if name == "play":
            return (w["x"] + 39, bottom)
        if name == "save":
            return at(w, *TOP["video_save"])
        if name == "camera":
            return at(w, *TOP["video_camera"])
        return at(w, *TOP[name])  # copy, more

    def click(self, name):
        self.c.click(*self.pos(name))

    def picture(self):
        """The part of the window that shows the video."""
        w = self.win
        return (w["x"] + 4, w["y"] + 62, w["x"] + w["w"] - 4, w["y"] + w["h"] - 80)
