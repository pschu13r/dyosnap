"""Headless GNOME: input through Mutter's RemoteDesktop API, pictures and window list
through GNOME Shell (needs --unsafe-mode), clipboard through XWayland (wl-paste needs a
focused window there)."""
import glob
import json
import os
import subprocess
import time

from gi.repository import GLib

from backend import Backend, run, stop_unit, unit_active

RD = "org.gnome.Mutter.RemoteDesktop"
SC = "org.gnome.Mutter.ScreenCast"


class Gnome(Backend):
    name = "gnome"

    def ensure_session(self, log):
        if not unit_active("gnome-headless"):
            run(["bash", os.path.join(self.root, "session", "kde-down.sh")])
            p = run(["bash", os.path.join(self.root, "session", "gnome-up.sh")], timeout=90)
            log(p.stdout.decode() + p.stderr.decode())
            if p.returncode:
                raise RuntimeError("could not start the GNOME session")
            time.sleep(3)
        # A new session starts in the Activities overview. The hot corner would open it
        # again when the pointer passes the top left.
        self.shell("new Gio.Settings({schema_id: 'org.gnome.desktop.interface'})"
                   ".set_boolean('enable-hot-corners', false); Main.overview.hide(); true")
        time.sleep(0.5)

    def app_env(self):
        return {"WAYLAND_DISPLAY": "wayland-0", "XDG_CURRENT_DESKTOP": "ubuntu:GNOME",
                "XDG_SESSION_TYPE": "wayland"}

    def shell(self, js):
        ok, result = self.call("org.gnome.Shell", "/org/gnome/Shell", "org.gnome.Shell", "Eval",
                               GLib.Variant("(s)", (js,)), "(bs)").unpack()
        if not ok:
            raise RuntimeError("GNOME Shell Eval failed: " + result)
        return json.loads(result) if result else None

    def screenshot(self, path):
        self.call("org.gnome.Shell.Screenshot", "/org/gnome/Shell/Screenshot",
                  "org.gnome.Shell.Screenshot", "Screenshot",
                  GLib.Variant("(bbs)", (False, False, path)), "(bs)", timeout=10000)

    def windows(self):
        return self.shell(
            "global.get_window_actors().map(a => { const w = a.meta_window;"
            " const r = w.get_frame_rect(); return {title: w.get_title() || '',"
            " cls: w.get_wm_class() || '', x: r.x, y: r.y, w: r.width, h: r.height,"
            " kind: String(w.window_type)}; })")

    def banners(self):
        return self.shell(
            "Main.messageTray.getSources().flatMap(s => s.notifications.map("
            "n => (n.title || '') + ' | ' + (n.body || '')))")

    def clear_banners(self):
        self.shell("Main.messageTray.getSources().forEach(s =>"
                   " [...s.notifications].forEach(n => n.destroy())); true")

    # --- desktop settings that cases change ------------------------------------------
    SHORTCUTS = ("org.gnome.settings-daemon.global-shortcuts.application:"
                 "/org/gnome/settings-daemon/global-shortcuts/io.github.pschu13r.DyoSnap/")
    KEYS_OF_STATE = (("org.gnome.shell", "enabled-extensions"), (SHORTCUTS, "shortcuts"),
                     ("org.gnome.desktop.interface", "color-scheme"),
                     ("org.gnome.desktop.notifications", "show-banners"))

    def gsettings(self, *args):
        p = run(["gsettings", *args])
        if p.returncode:
            raise RuntimeError("gsettings %s: %s" % (args[0], p.stderr.decode().strip()))
        return p.stdout.decode().strip()

    def desktop_state(self):
        return [[s, k, self.gsettings("get", s, k)] for s, k in self.KEYS_OF_STATE]

    def set_desktop_state(self, state):
        for schema, key, value in state:
            if self.gsettings("get", schema, key) != value:
                self.gsettings("set", schema, key, value)

    def set_shortcut(self, action, keys):
        """Give a DyoSnap action a key in GNOME Settings, e.g. "<Super><Shift>b" (None: remove it).
        Writing the setting alone is not enough: nothing tells the app or grabs the key."""
        value = GLib.Variant.parse(GLib.VariantType("a(sa{sv})"), self.gsettings("get", self.SHORTCUTS, "shortcuts"))
        # The dialog lists the actions by their description.
        rows = [i for i, _ in sorted(value.unpack(), key=lambda e: e[1].get("description", "").lower())]
        row = rows.index(action)
        if row > 8:
            raise RuntimeError("shortcut row %d is below the fold of the dialog" % row)
        args = ["systemd-run", "--user", "--quiet", "--collect", "--unit=e2e-settings"]
        for k, v in dict(self.app_env(), XDG_CURRENT_DESKTOP="GNOME").items():
            args += ["-E", "%s=%s" % (k, v)]
        run(args + ["/usr/bin/gnome-control-center", "applications", "io.github.pschu13r.DyoSnap"])
        try:
            end = time.time() + 15
            win = None
            while not win:
                win = next((w for w in self.windows() if w["cls"] == "org.gnome.Settings"), None)
                if time.time() > end:
                    raise RuntimeError("GNOME Settings did not open")
                time.sleep(0.5)
            time.sleep(4)
            self.click(win["x"] + 819, win["y"] + 544)  # Global Shortcuts
            time.sleep(2)
            # The row's button to remove the key (652) or to set one (688).
            self.click(win["x"] + (688 if keys else 652), win["y"] + 160 + 55 * row)
            time.sleep(1.5)
            if keys:
                *mods, key = keys.replace("<", "").split(">")
                self.key(*mods, key)
                time.sleep(1)
                self.click(win["x"] + 636, win["y"] + 192)  # Set
                time.sleep(1.5)
        finally:
            stop_unit("e2e-settings")
            time.sleep(1)

    def set_dark(self, dark):
        self.gsettings("set", "org.gnome.desktop.interface", "color-scheme", "prefer-dark" if dark else "default")

    def do_not_disturb(self, on):
        self.gsettings("set", "org.gnome.desktop.notifications", "show-banners", "false" if on else "true")

    def close_window(self, win):
        self.shell("global.get_window_actors().filter(a => a.meta_window.get_wm_class() === %s)"
                   ".forEach(a => a.meta_window.delete(global.get_current_time())); true" % json.dumps(win["cls"]))

    def maximize_state(self, win):
        return self.shell("global.get_window_actors().some(a => { const w = a.meta_window;"
                          " return w.get_title() === %s && w.is_maximized(); })" % json.dumps(win["title"]))

    # --- clipboard -----------------------------------------------------------------
    def _x(self):
        env = dict(os.environ, DISPLAY=":0")
        auth = glob.glob(os.environ["XDG_RUNTIME_DIR"] + "/.mutter-Xwaylandauth.*")
        if auth:
            env["XAUTHORITY"] = auth[0]
        return env

    def clip_types(self):
        try:
            p = run(["xclip", "-selection", "clipboard", "-t", "TARGETS", "-o"], env=self._x(), timeout=6)
        except subprocess.TimeoutExpired:
            return []
        return p.stdout.decode(errors="replace").split()

    def clip_get(self, mime):
        try:
            return run(["xclip", "-selection", "clipboard", "-t", mime, "-o"], env=self._x(), timeout=10).stdout
        except subprocess.TimeoutExpired:
            return b""

    def clip_text(self):
        try:
            p = run(["xclip", "-selection", "clipboard", "-o"], env=self._x(), timeout=6)
        except subprocess.TimeoutExpired:
            return ""
        return p.stdout.decode(errors="replace")

    def clip_set(self, data, mime):
        # xclip stays in the background and serves the selection.
        args = ["xclip", "-selection", "clipboard", "-i"]
        if mime != "text/plain":
            args += ["-t", mime]
        p = subprocess.Popen(args, env=self._x(), stdin=subprocess.PIPE,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        p.communicate(data, timeout=6)

    # --- input ---------------------------------------------------------------------
    def _input_start(self):
        self.rd = self.call(RD, "/org/gnome/Mutter/RemoteDesktop", RD, "CreateSession", None, "(o)").unpack()[0]
        sid = self.prop(RD, self.rd, RD + ".Session", "SessionId")
        sc = self.call(SC, "/org/gnome/Mutter/ScreenCast", SC, "CreateSession",
                       GLib.Variant("(a{sv})", ({"remote-desktop-session-id": GLib.Variant("s", sid)},)),
                       "(o)").unpack()[0]
        self.stream = self.call(SC, sc, SC + ".Session", "RecordMonitor",
                                GLib.Variant("(sa{sv})", ("", {})), "(o)").unpack()[0]
        self.call(RD, self.rd, RD + ".Session", "Start")

    def _input_stop(self):
        try:
            self.call(RD, self.rd, RD + ".Session", "Stop")
        except GLib.Error:
            pass

    def _rd(self, method, args):
        self.call(RD, self.rd, RD + ".Session", method, args)

    def _motion(self, x, y):
        self._rd("NotifyPointerMotionAbsolute", GLib.Variant("(sdd)", (self.stream, float(x), float(y))))

    def _button(self, code, down):
        self._rd("NotifyPointerButton", GLib.Variant("(ib)", (code, down)))

    def _wheel(self, steps):
        self._rd("NotifyPointerAxisDiscrete", GLib.Variant("(ui)", (0, steps)))

    def _key(self, sym, down):
        self._rd("NotifyKeyboardKeysym", GLib.Variant("(ub)", (sym, down)))
