"""Headless KDE Plasma: input through KWin's fake input protocol (kfake), pictures through
KWin's ScreenShot2, window list through a KWin script, clipboard with wl-clipboard."""
import json
import os
import subprocess
import tempfile
import time

from gi.repository import Gio, GLib
from PIL import Image

from backend import Backend, run, unit_active

SINK = """<node><interface name="io.github.pschu13r.E2E"><method name="Windows">
<arg type="s" direction="in"/></method></interface></node>"""


class Kde(Backend):
    name = "kde"

    def __init__(self, root):
        super().__init__(root)
        self.bin = os.path.join(os.path.dirname(root), "bin")
        self.kfake = None
        self._reply = None
        info = Gio.DBusNodeInfo.new_for_xml(SINK)
        self.bus.register_object("/e2e", info.interfaces[0], self._on_call, None, None)

    def _on_call(self, _bus, _sender, _path, _iface, _method, params, invocation):
        self._reply = params.unpack()[0]
        invocation.return_value(None)

    def ensure_session(self, log):
        p = run(["bash", os.path.join(self.root, "kde-input", "build.sh"), self.bin], timeout=60)
        if p.returncode:
            raise RuntimeError("could not build kfake: " + p.stderr.decode()[-300:])
        if not (unit_active("e2e-kde-kwin") or unit_active("kde-kwin")):
            p = run(["bash", os.path.join(self.root, "session", "kde-up.sh"), self.bin], timeout=120)
            log(p.stdout.decode() + p.stderr.decode())
            if p.returncode:
                raise RuntimeError("could not start the KDE session: " + p.stderr.decode()[-300:])

    def app_env(self):
        return {"WAYLAND_DISPLAY": "wayland-0", "XDG_CURRENT_DESKTOP": "KDE", "XDG_SESSION_TYPE": "wayland",
                "XDG_DATA_DIRS": "/usr/local/share:/usr/share:/var/lib/snapd/desktop"}

    def _env(self):
        return dict(os.environ, **self.app_env())

    def screenshot(self, path):
        r, w = os.pipe()
        fds = Gio.UnixFDList.new_from_array([w])  # takes ownership of w
        opts = {"include-cursor": GLib.Variant("b", False), "native-resolution": GLib.Variant("b", True)}
        res, _ = self.bus.call_with_unix_fd_list_sync(
            "org.kde.KWin", "/org/kde/KWin/ScreenShot2", "org.kde.KWin.ScreenShot2", "CaptureActiveScreen",
            GLib.Variant("(a{sv}h)", (opts, 0)), GLib.VariantType("(a{sv})"), 0, 5000, fds, None)
        info = res.unpack()[0]
        del fds
        need = info["stride"] * info["height"]
        data = bytearray()
        with os.fdopen(r, "rb") as f:
            while len(data) < need:
                chunk = f.read(need - len(data))
                if not chunk:
                    break
                data += chunk
        Image.frombytes("RGB", (info["width"], info["height"]), bytes(data), "raw", "BGRX",
                        info["stride"]).save(path, compress_level=1)

    def windows(self):
        return self._script("""const out = workspace.windowList().map(function (w) { const g = w.frameGeometry;
  return {title: w.caption || "", cls: String(w.resourceClass), x: Math.round(g.x), y: Math.round(g.y),
    w: Math.round(g.width), h: Math.round(g.height),
    kind: w.notification ? "notification" : w.normalWindow ? "normal" : w.dialog ? "dialog" : "other"}; });""")

    def clear_banners(self):
        """Dismiss notifications: Plasma keeps popups up while nobody is "active", and they
        would end up in captures and pass for a new one."""
        def notifications(method, args, rtype=None):
            return self.call("org.freedesktop.Notifications", "/org/freedesktop/Notifications",
                             "org.freedesktop.Notifications", method, args, rtype)
        if not any(w["kind"] == "notification" for w in self.windows()):
            return
        # There is no list call: a new one tells the highest id so far.
        last = notifications("Notify", GLib.Variant("(susssasa{sv}i)", ("e2e", 0, "", " ", "", [], {}, 1)),
                             "(u)").unpack()[0]
        for ident in range(last, max(0, last - 60), -1):
            try:
                notifications("CloseNotification", GLib.Variant("(u)", (ident,)))
            except GLib.Error:
                pass
        time.sleep(0.5)

    # --- desktop settings that cases change ------------------------------------------
    COMPONENT = "io.github.pschu13r.DyoSnap"
    KEY_CODES = {"Meta": 0x10000000, "Shift": 0x02000000, "Ctrl": 0x04000000, "Alt": 0x08000000}

    def _accel(self, method, args, rtype=None):
        return self.call("org.kde.kglobalaccel", "/kglobalaccel", "org.kde.KGlobalAccel", method, args, rtype)

    def _actions(self):
        ids = self._accel("allActionsForComponent", GLib.Variant("(as)", ([self.COMPONENT, "", "", ""],)),
                          "(aas)").unpack()[0]
        return {i[1]: list(i) for i in ids}

    def _scheme(self):
        p = run(["kreadconfig6", "--file", "kdeglobals", "--group", "General", "--key", "ColorScheme"],
                env=self._env())
        return p.stdout.decode().strip()

    def desktop_state(self):
        keys = {n: list(self._accel("shortcut", GLib.Variant("(as)", (i,)), "(ai)").unpack()[0])
                for n, i in self._actions().items()}
        return {"keys": keys, "scheme": self._scheme()}

    def set_desktop_state(self, state):
        for name, ident in self._actions().items():
            if name in state["keys"]:
                self._accel("setForeignShortcut", GLib.Variant("(asai)", (ident, state["keys"][name])))
            elif name.startswith("folder"):  # added by a case
                self._accel("unregister", GLib.Variant("(ss)", (self.COMPONENT, name)), "(b)")
        if self._scheme() != state["scheme"]:
            run(["plasma-apply-colorscheme", state["scheme"] or "BreezeLight"], env=self._env())

    def set_shortcut(self, action, keys):
        """Give a DyoSnap action a key as System Settings would, e.g. "<Shift><Super>b"."""
        codes = [0]
        if keys:
            *mods, key = keys.replace("<Super>", "Meta+").replace("<Shift>", "Shift+").split("+")
            codes = [sum(self.KEY_CODES[m] for m in mods) + ord(key.upper())]
        self._accel("setForeignShortcut", GLib.Variant("(asai)", (self._actions()[action], codes)))

    def set_dark(self, dark):
        run(["plasma-apply-colorscheme", "BreezeDark" if dark else "BreezeLight"], env=self._env())
        time.sleep(1.5)

    def do_not_disturb(self, on):
        if on:
            self._inhibit = self.call("org.freedesktop.Notifications", "/org/freedesktop/Notifications",
                                      "org.freedesktop.Notifications", "Inhibit",
                                      GLib.Variant("(ssa{sv})", ("e2e", "test", {})), "(u)").unpack()[0]
        elif getattr(self, "_inhibit", None) is not None:
            self.call("org.freedesktop.Notifications", "/org/freedesktop/Notifications",
                      "org.freedesktop.Notifications", "UnInhibit", GLib.Variant("(u)", (self._inhibit,)))
            self._inhibit = None

    def close_window(self, win):
        self._script("workspace.windowList().forEach(function (w) { if (String(w.resourceClass) === %s)"
                     " w.closeWindow(); }); const out = [];" % json.dumps(win["cls"]))

    def maximize_state(self, win):
        return self._script("const out = workspace.windowList().some(function (w) { return w.caption === %s"
                            " && w.frameGeometry.width >= 1900; });" % json.dumps(win["title"]))

    def _script(self, body):
        """Run a KWin script; it sends its `out` back over D-Bus."""
        js = body + """
callDBus("%s", "/e2e", "io.github.pschu13r.E2E", "Windows", JSON.stringify(out));
""" % self.bus.get_unique_name()
        fd, path = tempfile.mkstemp(suffix=".js")
        os.write(fd, js.encode())
        os.close(fd)
        name = "e2e-windows-%d" % os.getpid()
        self._reply = None
        try:
            ident = self.call("org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting", "loadScript",
                              GLib.Variant("(ss)", (path, name)), "(i)").unpack()[0]
            self.call("org.kde.KWin", "/Scripting/Script%d" % ident, "org.kde.kwin.Script", "run")
            ctx = GLib.MainContext.default()
            end = time.time() + 3
            while self._reply is None and time.time() < end:
                if not ctx.iteration(False):
                    time.sleep(0.01)
        finally:
            self.call("org.kde.KWin", "/Scripting", "org.kde.kwin.Scripting", "unloadScript",
                      GLib.Variant("(s)", (name,)))
            os.unlink(path)
        if self._reply is None:
            raise RuntimeError("no window list from KWin")
        return json.loads(self._reply)

    def banners(self):
        return ["banner %dx%d@%d,%d %s" % (w["w"], w["h"], w["x"], w["y"], w["title"])
                for w in self.windows() if w["kind"] == "notification"]

    def clip_types(self):
        try:
            return run(["wl-paste", "-l"], env=self._env(), timeout=6).stdout.decode(errors="replace").split("\n")
        except subprocess.TimeoutExpired:
            return []

    def clip_get(self, mime):
        try:
            return run(["wl-paste", "-n", "-t", mime], env=self._env(), timeout=10).stdout
        except subprocess.TimeoutExpired:
            return b""

    def clip_text(self):
        if not any(t.startswith("text/") or t == "UTF8_STRING" for t in self.clip_types()):
            return ""
        try:
            return run(["wl-paste", "-n"], env=self._env(), timeout=6).stdout.decode(errors="replace")
        except subprocess.TimeoutExpired:
            return ""

    def clip_set(self, data, mime):
        # Name the type: without it wl-copy guesses, and in this session it guesses wrong.
        args = ["wl-copy", "-t", "text/plain;charset=utf-8" if mime == "text/plain" else mime]
        p = subprocess.Popen(args, env=self._env(), stdin=subprocess.PIPE,
                             stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
        p.communicate(data, timeout=6)

    # --- input ---------------------------------------------------------------------
    def _input_start(self):
        self.kfake = subprocess.Popen([os.path.join(self.bin, "kfake")], env=self._env(), text=True,
                                      stdin=subprocess.PIPE, stdout=subprocess.PIPE)

    def _input_stop(self):
        self.kfake.stdin.close()
        try:
            self.kfake.wait(5)
        except subprocess.TimeoutExpired:
            self.kfake.kill()

    def _send(self, line):
        self.kfake.stdin.write(line + "\n")
        self.kfake.stdin.flush()
        if self.kfake.stdout.readline().strip() != "ok":
            raise RuntimeError("kfake did not answer")

    def _motion(self, x, y):
        self._send("abs %s %s" % (x, y))

    def _button(self, code, down):
        self._send("btn %d %d" % (code, down))

    def _wheel(self, steps):
        self._send("axis 0 %d" % (15 * steps))

    def _key(self, sym, down):
        self._send("sym %d %d" % (sym, down))
