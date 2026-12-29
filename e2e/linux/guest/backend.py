"""What a test needs from a desktop session. gnome.py and kde.py fill in the primitives."""
import os
import subprocess
import time

from gi.repository import Gio, GLib

SCREEN = (1920, 1080)

KEYS = {
    "Escape": 0xFF1B, "Return": 0xFF0D, "Tab": 0xFF09, "BackSpace": 0xFF08, "Delete": 0xFFFF,
    "Control": 0xFFE3, "Alt": 0xFFE9, "Shift": 0xFFE1, "Super": 0xFFEB,
    "Up": 0xFF52, "Down": 0xFF54, "Left": 0xFF51, "Right": 0xFF53,
    "Home": 0xFF50, "End": 0xFF57, "space": 0x20,
}
BUTTONS = {"left": 0x110, "right": 0x111, "middle": 0x112}


def keysym(name):
    if name in KEYS:
        return KEYS[name]
    if len(name) == 1:
        return ord(name) if ord(name) < 0x100 else 0x01000000 + ord(name)
    if name.startswith("F") and name[1:].isdigit():
        return 0xFFBE + int(name[1:]) - 1
    raise ValueError("unknown key " + name)


def run(args, env=None, timeout=20, **kw):
    return subprocess.run(args, env=env, timeout=timeout, capture_output=True, **kw)


def systemctl(*args):
    return run(["systemctl", "--user", *args]).stdout.decode().strip()


def unit_active(unit):
    return systemctl("is-active", unit) == "active"


def stop_unit(unit):
    systemctl("stop", unit)
    systemctl("reset-failed", unit)


class Backend:
    name = "?"

    def __init__(self, root):
        self.root = root  # folder with session/ and kde-input/
        self.bus = Gio.bus_get_sync(Gio.BusType.SESSION)
        self._input = False
        self.pointer = (100, 900)

    # --- session, implemented by the desktop -------------------------------------
    def ensure_session(self, log):
        raise NotImplementedError

    def app_env(self):
        raise NotImplementedError

    def screenshot(self, path):
        raise NotImplementedError

    def windows(self):
        """All windows: dicts with title, cls, x, y, w, h, kind."""
        raise NotImplementedError

    def clip_types(self):
        raise NotImplementedError

    def clip_get(self, mime):
        raise NotImplementedError

    def clip_text(self):
        raise NotImplementedError

    def clip_set(self, data, mime):
        raise NotImplementedError

    def banners(self):
        """Notifications the desktop shows or lists right now, as strings."""
        raise NotImplementedError

    def clear_banners(self):
        pass

    def _input_start(self):
        raise NotImplementedError

    def _input_stop(self):
        raise NotImplementedError

    def _motion(self, x, y):
        raise NotImplementedError

    def _button(self, code, down):
        raise NotImplementedError

    def _key(self, sym, down):
        raise NotImplementedError

    def _wheel(self, steps):
        raise NotImplementedError

    # --- input -------------------------------------------------------------------
    def input_open(self):
        """One input session stays open: GNOME's seat only has a keyboard while one exists."""
        if self._input:
            return
        self._input_start()
        self._input = True
        time.sleep(0.4)
        # The first key of a new session is lost.
        self._key(KEYS["Shift"], True)
        self._key(KEYS["Shift"], False)
        # So is the first motion: without this the compositor does not show the pointer yet.
        x, y = self.pointer
        self._motion(x + 3, y)
        time.sleep(0.05)
        self._motion(x, y)
        time.sleep(0.3)

    def input_close(self, pause=0.4):
        """`pause` lets the desktop take away its sharing indicator before a picture."""
        if self._input:
            self._input = False
            self._input_stop()
            time.sleep(pause)

    def move(self, x, y):
        self.input_open()
        self._motion(x, y)
        self.pointer = (x, y)
        time.sleep(0.05)

    def down(self, button="left"):
        self.input_open()
        self._button(BUTTONS[button], True)
        time.sleep(0.05)

    def up(self, button="left"):
        self.input_open()
        self._button(BUTTONS[button], False)
        time.sleep(0.05)

    # The pauses around pointer and keys stay: nothing tells when the app under test has handled
    # a motion or a key, and input that comes too fast gets lost.
    def click(self, x, y, button="left", times=1):
        self.move(x - 3, y)
        time.sleep(0.08)
        self.move(x, y)
        time.sleep(0.12)
        for _ in range(times):
            self.down(button)
            self.up(button)
        time.sleep(0.15)

    def drag(self, x1, y1, x2, y2, hold=(), release=True, steps=12):
        """Drag with the left button; `hold` are keys kept down while dragging."""
        self.move(x1 + 4, y1 + 4)
        time.sleep(0.05)
        self.move(x1, y1)
        time.sleep(0.1)
        for k in hold:
            self.key_down(k)
        self.down()
        for i in range(1, steps + 1):
            self.move(x1 + (x2 - x1) * i / steps, y1 + (y2 - y1) * i / steps)
        time.sleep(0.1)
        if release:
            self.up()
        for k in hold:
            self.key_up(k)
        time.sleep(0.15)

    def scroll(self, x, y, steps):
        """Turn the mouse wheel over a point; positive steps scroll down."""
        self.move(x - 3, y)
        time.sleep(0.3)
        self.move(x, y)
        time.sleep(0.2)
        for _ in range(abs(steps)):
            self._wheel(1 if steps > 0 else -1)
            time.sleep(0.05)
        time.sleep(0.5)

    def key_down(self, name):
        self.input_open()
        self._key(keysym(name), True)
        time.sleep(0.03)

    def key_up(self, name):
        self.input_open()
        self._key(keysym(name), False)
        time.sleep(0.03)

    def key(self, *names):
        """One chord, e.g. key("Control", "z")."""
        for n in names:
            self.key_down(n)
        for n in reversed(names):
            self.key_up(n)
        time.sleep(0.15)

    def type(self, text):
        for ch in text:
            self.key_down(ch)
            self.key_up(ch)
        time.sleep(0.2)

    def release_all(self):
        """After a failed case: let go of buttons and modifiers."""
        if not self._input:
            return
        try:
            for code in BUTTONS.values():
                self._button(code, False)
            for k in ("Control", "Shift", "Alt", "Super"):
                self._key(KEYS[k], False)
        except Exception:
            pass

    # --- D-Bus helpers ------------------------------------------------------------
    def call(self, dest, path, iface, method, args=None, rtype=None, timeout=5000):
        return self.bus.call_sync(dest, path, iface, method, args,
                                  GLib.VariantType(rtype) if rtype else None, 0, timeout, None)

    def prop(self, dest, path, iface, name):
        return self.call(dest, path, "org.freedesktop.DBus.Properties", "Get",
                         GLib.Variant("(ss)", (iface, name)), "(v)").unpack()[0]

    # --- tray ----------------------------------------------------------------------
    def tray_item(self):
        """(bus name, object path) of DyoSnap's tray icon, or None."""
        try:
            items = self.prop("org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher",
                              "org.kde.StatusNotifierWatcher", "RegisteredStatusNotifierItems")
        except GLib.Error:
            return None
        for item in items:
            name, _, path = item.partition("/")
            path = "/" + path if path else "/StatusNotifierItem"
            try:
                ident = self.prop(name, path, "org.kde.StatusNotifierItem", "Id")
            except GLib.Error:
                continue
            if "dyosnap" in ident.lower():
                return name, path
        return None

    def tray_menu(self):
        """Flat list of (id, label, props) of the tray menu."""
        item = self.tray_item()
        if not item:
            raise RuntimeError("no tray icon")
        menu = self.prop(item[0], item[1], "org.kde.StatusNotifierItem", "Menu")
        _, layout = self.call(item[0], menu, "com.canonical.dbusmenu", "GetLayout",
                              GLib.Variant("(iias)", (0, -1, [])), "(u(ia{sv}av))").unpack()
        out = []

        def walk(node):
            ident, props, children = node
            if props.get("label"):
                # "_" marks the mnemonic, "__" is a real underscore.
                label = props["label"].replace("__", "\0").replace("_", "").replace("\0", "_")
                out.append((ident, label, props))
            elif props.get("type") == "separator":
                out.append((ident, "-", props))
            for child in children:
                walk(child)

        walk(layout)
        return item[0], menu, out

    def tray_click(self, label):
        """Choose a tray menu entry whose label starts with `label` (over D-Bus)."""
        name, menu, entries = self.tray_menu()
        for ident, text, props in entries:
            if text.startswith(label) and props.get("enabled", True) and props.get("visible", True):
                self.call(name, menu, "com.canonical.dbusmenu", "Event",
                          GLib.Variant("(isvu)", (ident, "clicked", GLib.Variant("i", 0), 0)))
                return
        raise RuntimeError("no tray entry %r in %s" % (label, [e[1] for e in entries]))
