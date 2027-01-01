"""Case registry and the helpers every case uses.

A case is a function with @case("ID"). It gets a Case object, brings the app into a known
state, acts, and records checks. The verdict follows from what was recorded:
  any failed check                -> fail
  c.eyes(...) used, checks fine   -> look
  checks only, all fine           -> pass
So use c.eyes() for every part of "Expected" that the shell did not check.
"""
import hashlib
import json
import os
import re
import shutil
import subprocess
import time

import images
import ui
from backend import SCREEN, run, stop_unit, systemctl, unit_active

CASES = {}
W, H = SCREEN

# Colours of the test picture (scene.py).
BLUE = (0x3A, 0x7B, 0xD5)
GREEN = (0x2E, 0x8B, 0x57)
SAND = (0xE8, 0xD9, 0xB0)
GREY = (0x6E, 0x6E, 0x6E)

# Pixels of the test picture that no panel, text line or moving square covers: one per quadrant.
CORNERS = ((12, 200), (W - 12, 200), (12, H - 200), (W - 12, H - 200))

# The area most cases drag: 500 x 240 pixels of plain blue in the top left quadrant.
AREA = (200, 260, 700, 500)

SNAP_NAME = r"Snap \d{4}-\d\d-\d\d \d\d-\d\d-\d\d"


def case(cid, desktops=("gnome", "kde"), timeout=150):
    def add(fn):
        if cid in CASES:
            raise RuntimeError("case %s is defined twice" % cid)
        CASES[cid] = (fn, desktops, timeout)
        return fn
    return add


class Stop(Exception):
    """A step did not happen: the case fails with this reason."""


def user_dir(key, fallback):
    """XDG user folder like the app's `dirs` crate reads it."""
    try:
        with open(os.path.expanduser("~/.config/user-dirs.dirs")) as f:
            for line in f:
                m = re.match(r'%s="\$HOME/(.+)"' % key, line.strip())
                if m:
                    return os.path.expanduser("~/" + m.group(1))
    except OSError:
        pass
    return os.path.expanduser(fallback)


class Env:
    """What stays the same for all cases of a run."""

    def __init__(self, be, binary, work, log):
        self.be = be
        self.bin = binary
        self.work = work
        self.out = os.path.join(work, "out")
        self.files = os.path.join(work, "files")
        self.tmp = os.path.join(os.environ["XDG_RUNTIME_DIR"], "dyosnap-e2e")
        self.log = log
        self.config = os.path.expanduser("~/.config/DyoSnap")
        self.save = os.path.join(user_dir("XDG_PICTURES_DIR", "~"), "DyoSnap")
        self.movies = user_dir("XDG_VIDEOS_DIR", "~/Movies")
        self.runtime = os.path.join(os.environ["XDG_RUNTIME_DIR"], "dyosnap")
        self.state = os.path.expanduser("~/.local/state/dyosnap")
        self.autostart = os.path.expanduser("~/.config/autostart/io.github.pschu13r.DyoSnap.desktop")


class Case:
    def __init__(self, cid, env):
        self.id = cid
        self.env = env
        self.be = env.be
        self.values = []
        self.fails = []
        self.to_see = []
        self.shots = []
        self.launched = False
        self.may_quit = False
        self.marker = "E2E-MARKER-" + cid
        self.cleanups = []  # run after the case, also after a failed one
        self.app_vars = {}  # extra environment of the app unit
        self.log_start = 0
        self.notify = None

    # --- verdict -----------------------------------------------------------------
    def ok(self, label, good, actual=None):
        """A check. `actual` is the value that decided it."""
        text = label if actual is None else "%s %s" % (label, actual)
        self.env.log("  check %s: %s" % ("ok" if good else "FAILED", text))
        (self.values if good else self.fails).append(text)
        return bool(good)

    def eq(self, label, actual, want):
        return self.ok(label, actual == want, actual if actual == want else "%s (want %s)" % (actual, want))

    def note(self, text):
        self.env.log("  note: " + text)
        self.values.append(text)

    def eyes(self, what):
        """This part of Expected was not checked here: somebody has to look."""
        self.to_see.append(what)

    # --- state -------------------------------------------------------------------
    def stop_app(self):
        stop_unit("dyosnap")
        for _ in range(30):
            if run(["pgrep", "-x", "dyosnap"]).returncode:
                return
            time.sleep(0.1)
        raise Stop("dyosnap still runs after stopping its unit")

    def stop_helpers(self):
        for unit in ("e2e-scene", "e2e-app", "e2e-notify"):
            stop_unit(unit)

    def clear_folder(self, path):
        os.makedirs(path, exist_ok=True)
        os.chmod(path, 0o755)
        for name in os.listdir(path):
            p = os.path.join(path, name)
            if os.path.isdir(p) and not os.path.islink(p):
                os.chmod(p, 0o755)
                shutil.rmtree(p)
            else:
                os.unlink(p)

    def reset(self, settings=None):
        """App stopped, empty save folders, default settings, a marker on the clipboard.
        `settings` holds the keys that differ from the defaults."""
        env = self.env
        self.stop_app()
        self.stop_helpers()
        self.clear_folder(env.save)
        self.clear_folder(env.movies)
        os.makedirs(env.config, exist_ok=True)
        for name in os.listdir(env.config):
            # The screen share tokens stay: without them the desktop asks again.
            if name == "settings.json" or name.startswith("latest-"):
                os.unlink(os.path.join(env.config, name))
        if os.path.isdir(env.runtime):
            for name in os.listdir(env.runtime):
                if name.startswith(("rec-", "screencast-")) and name.endswith((".mp4", ".mov", ".gif")):
                    os.unlink(os.path.join(env.runtime, name))
        if os.path.exists(env.autostart):  # Launch at login is off on a fresh profile
            os.unlink(env.autostart)
        self.write_settings(dict({"welcomed": True}, **(settings or {})))
        crash = os.path.join(env.state, "crash.log")
        if os.path.exists(crash):
            os.unlink(crash)
        try:
            self.log_start = os.path.getsize(os.path.join(env.state, "dyosnap.log"))
        except OSError:
            self.log_start = 0
        self.be.clear_banners()
        self.set_marker()

    def write_settings(self, data):
        with open(os.path.join(self.env.config, "settings.json"), "w") as f:
            json.dump(data, f)

    def settings(self):
        with open(os.path.join(self.env.config, "settings.json")) as f:
            return json.load(f)

    def set_marker(self):
        self.be.clip_set(self.marker.encode(), "text/plain")
        self.wait("marker on the clipboard", lambda: self.be.clip_text() == self.marker, 5)

    def unit(self, unit, *cmd, **extra_env):
        """Start a helper program in the session as a systemd unit."""
        stop_unit(unit)
        args = ["systemd-run", "--user", "--quiet", "--collect", "--unit=" + unit]
        for k, v in dict(self.be.app_env(), **extra_env).items():
            args += ["-E", "%s=%s" % (k, v)]
        p = run(args + list(cmd))
        if p.returncode:
            raise Stop("could not start %s: %s" % (unit, p.stderr.decode().strip()))

    def scene(self, *opts):
        self.unit("e2e-scene", "/usr/bin/python3", os.path.join(os.path.dirname(__file__), "scene.py"),
                  *opts, GDK_BACKEND="wayland")
        self.wait("test picture window", self.scene_window, 10)
        if "--swap" in opts:
            # Kept, for CAP-15: the app shows its full screen window for about 0.1 s also when
            # there is nothing to choose, and the case looks for one every 0.2 s. With a shorter
            # pause here the app answers sooner and a look falls into that moment.
            time.sleep(1.2)
            return
        # Drawn and fully opaque: the exact colours reach the edges when the map animation is over.
        self.until(lambda: self.shows(CORNERS, (BLUE, GREEN, SAND, GREY)), 1.2)

    def shows(self, points, colours):
        img = self.screen()
        return all(max(abs(a - b) for a, b in zip(images.pixel(img, *p), colour)) <= 3
                   for p, colour in zip(points, colours))

    def scene_window(self):
        return next((w for w in self.be.windows() if w["title"] == "E2E scene"), None)

    def cleanup(self, fn):
        """Undo something a case changed outside DyoSnap's own folders."""
        self.cleanups.append(fn)

    def keep_desktop(self):
        """Put shortcuts, appearance and extensions back after this case."""
        saved = self.be.desktop_state()
        self.cleanup(lambda: self.be.set_desktop_state(saved))

    def launch(self, *args, background=True, tray=True):
        args = (["--background"] if background else []) + list(args)
        before = self.log_size()
        self.unit("dyosnap", self.env.bin, *args, RUST_BACKTRACE="1", **self.app_vars)
        self.launched = True
        if not tray:  # Kept: without a tray host nothing shows the start, and INS-12 then watches for no window.
            time.sleep(3)
            return
        self.wait("DyoSnap tray icon", self.be.tray_item, 15)
        # The shortcuts are bound through the portal shortly after the tray icon; the app logs
        # them once the desktop has answered. Without that line (shortcuts off, a dialog of the
        # desktop still open) the case goes on after 1.5 s.
        self.until(lambda: "global shortcuts: {" in self.log_from(before), 1.5)
        time.sleep(0.3)  # the tray menu and the panel take them over just after that line

    def restart(self):
        """Quit and start the app again, keeping settings and folders."""
        self.stop_app()
        self.launch()

    def open(self, settings=None, scene=(), args=(), background=True):
        """reset, test picture, app."""
        self.reset(settings)
        if scene is not None:
            self.scene(*scene)
        self.launch(*args, background=background)

    def second(self, *args):
        """Run dyosnap again while it runs (opens the home window or a file)."""
        env = dict(os.environ, **self.be.app_env())
        p = subprocess.run([self.env.bin, *args], env=env, timeout=15, capture_output=True)
        self.env.log("  second start rc=%d" % p.returncode)
        return p.returncode

    def running(self):
        return unit_active("dyosnap")

    # --- waiting ------------------------------------------------------------------
    # Fixed pauses that are left are on purpose: the time is what is tested (a delay, the
    # length of a recording, "nothing happens"), or there is no state to read (a tooltip's
    # delay, a dialog of the desktop that takes keys some time after it shows, the pointer
    # and key pauses in backend.py).
    def wait(self, what, fn, timeout=10):
        end = time.time() + timeout
        while True:
            value = fn()
            if value:
                return value
            if time.time() > end:
                raise Stop("timeout %ds: %s" % (timeout, what))
            time.sleep(0.1)

    def until(self, fn, timeout):
        """Before a check, instead of a fixed pause: back as soon as fn() holds, else after
        `timeout` seconds. It never fails a case itself: the check that follows decides."""
        end = time.time() + timeout
        while True:
            try:
                value = fn()
            except (Stop, OSError, ValueError, TypeError, KeyError, IndexError):  # not there yet
                value = None
            if value or time.time() >= end:
                return value
            time.sleep(0.1)

    def act_until(self, do, done, timeout=3, tries=3):
        """A click or key that must show an effect: do() it, and while done() does not hold
        after `timeout` seconds do it again, up to `tries` times. The VMs now and then lose one
        synthetic input. Each repeat is noted in the log. Returns whether the effect showed; the
        caller checks it. `done` must tell the new state, because a repeated toggle (Space)
        would undo the first one."""
        for attempt in range(1, tries + 1):
            do()
            if self.until(done, timeout):
                return True
            self.env.log("  note: input %d had no effect" % attempt)
        return False

    def toast_seen(self, text):
        """The app writes every toast to its log (the toast itself is on screen for 4 s only)."""
        return any("toast: " in line and text in line for line in self.app_log().splitlines())

    def check_toast(self, text, timeout=10):
        """A check: the app showed a toast that contains `text`."""
        return self.ok("toast %r" % text, self.until(lambda: self.toast_seen(text), timeout))

    def act(self, do, timeout, win=None):
        """Run do(), then wait until the screen (or the window `win`) has changed and two
        pictures in a row are equal; `timeout` seconds at the latest. For input that opens a
        menu, switches a tab and the like, where the next input needs the new picture."""
        rect = win and (win["x"], win["y"], win["x"] + win["w"], win["y"] + win["h"])
        before = self.screen()
        do()
        end = time.time() + timeout
        last = None
        while time.time() < end:
            time.sleep(0.1)
            img = self.screen()
            if last is not None and images.differing(last, img, rect) == 0 \
                    and images.differing(before, img, rect) != 0:
                return
            last = img

    def window_picker(self, timeout=3):
        """After the window capture key: GNOME's screenshot picker (KDE: DyoSnap's overlay) is
        up and still."""
        if self.be.name == "gnome":
            self.until(lambda: self.be.shell("Main.screenshotUI.visible"), timeout)
        else:
            self.until(self.overlay, timeout)
        self.settle()

    def video_ready(self, timeout):
        """The video window has its pictures: no ffmpeg reads the file any more and the screen
        stands still. `timeout` seconds at the latest."""
        def ready():
            if self.ffmpeg_count():
                return False
            first = self.screen()
            time.sleep(0.2)
            return images.differing(first, self.screen()) == 0 and not self.ffmpeg_count()
        self.until(ready, timeout)

    def close_windows(self):
        """Ctrl+W until no DyoSnap window is left."""
        for _ in range(4):
            count = len(self.windows())
            if count:
                self.be.key("Control", "w")
                self.until(lambda: len(self.windows()) < count, 0.8)
                time.sleep(0.2)  # the next window takes the keyboard focus
        self.no_window()

    def settle(self, tries=8):
        """Wait until the screen stops changing."""
        last = None
        for _ in range(tries):
            img = self.screen()
            if last is not None and images.differing(last, img) == 0:
                return img
            last = img
            time.sleep(0.3)
        return last

    # --- evidence -----------------------------------------------------------------
    def screen_path(self):
        path = os.path.join(self.env.tmp, "screen.png")
        self.be.screenshot(path)
        return path

    def screen(self):
        """A screenshot for checks only (not kept)."""
        return images.load(self.screen_path())

    def shot(self, label=""):
        """Screenshot <ID>-<desktop>[-n].png; returns it as a picture."""
        path = os.path.join(self.env.out, "%s-%s-%d.png" % (self.id, self.be.name, len(self.shots) + 1))
        self.be.screenshot(path)
        self.shots.append(path)
        self.env.log("  shot %s %s" % (os.path.basename(path), label))
        return images.load(path)

    def keep(self, data, name):
        """Store a result file (clipboard, video frame) next to the screenshots."""
        path = os.path.join(self.env.out, "%s-%s-%s" % (self.id, self.be.name, name))
        with open(path, "wb") as f:
            f.write(data)
        return path

    # --- windows ------------------------------------------------------------------
    def windows(self):
        """DyoSnap's windows (not its notifications)."""
        return [w for w in self.be.windows()
                if "dyosnap" in w["cls"].lower() and w["kind"] != "notification"]

    def no_window(self, timeout=10):
        self.wait("all DyoSnap windows gone", lambda: not self.windows(), timeout)

    def overlay(self):
        return next((w for w in self.windows() if w["w"] >= W and w["h"] >= H), None)

    def app_window(self):
        """An editor, video, home or settings window (smaller than the screen)."""
        return next((w for w in self.windows() if 400 < w["w"] < W and 300 < w["h"] < H), None)

    def open_overlay(self, key="c"):
        self.be.key("Super", "Shift", key)
        self.wait("overlay after Super+Shift+%s" % key.upper(), self.overlay, 10)
        self.settle()

    def wait_window(self, what="editor window", timeout=12):
        self.wait(what, lambda: not self.overlay() and self.app_window(), timeout)
        self.settle()
        return self.app_window()

    def capture(self, area=AREA, key="c"):
        """Capture an area and wait for the editor; returns its window."""
        self.open_overlay(key)
        self.be.drag(*area)
        win = self.wait_window()
        if self.settings().get("copy_image", True) is not False:
            self.wait("picture on the clipboard", self.clip_is_image, 10)
        return win

    def editor(self, area=AREA, colour=BLUE):
        """Capture an area of one colour and return the editor with the picture located."""
        win = self.capture(area)
        return ui.Editor(self, win, colour)

    def window_editor(self, colour=None, what="editor window"):
        """The editor that opened by other means; `colour` locates its picture."""
        win = self.wait_window(what)
        end = time.time() + 8
        while True:  # a window opened from the tray shows the home size for a moment first
            try:
                return ui.Editor(self, win, colour)
            except Stop:
                if time.time() > end:
                    raise
                time.sleep(0.2)
                win = self.app_window() or win

    def is_video_window(self, win):
        """The video window is dark in both appearances; the editor is light here."""
        x, y = win["x"], win["y"] + ui.TITLE[self.be.name]
        return images.brightness(self.screen(), (x + 2, y + 2, x + 60, y + 58)) < 90

    def home(self):
        """Open the home window by running dyosnap again."""
        self.second()
        win = self.wait("home window", lambda: self.app_window(), 10)
        self.settle()
        return self.app_window() or win

    def home_menu(self, row):
        win = self.home()
        x, y = ui.at(self.be.name, win, *ui.HOME["more"])
        self.act(lambda: self.be.click(x, y), 0.7, win)
        self.be.click(x - 90, win["y"] + ui.TITLE[self.be.name] + ui.HOME_MORE[row])

    def dialog_window(self):
        """A window that is not DyoSnap's and not the test picture: a file chooser."""
        return next((w for w in self.be.windows()
                     if w["title"] not in ("E2E scene", "") and "dyosnap" not in w["cls"].lower()
                     and w["kind"] != "notification" and w["cls"] != "plasmashell" and w["w"] > 0), None)

    def dialog(self, timeout=10):
        win = self.wait("file dialog", self.dialog_window, timeout)
        time.sleep(1.2)
        return self.dialog_window() or win

    def dialog_enter(self, path, save=False):
        """Choose a full path in the file chooser and confirm; waits until it is gone."""
        be = self.be
        if be.name == "gnome" and save:  # the name field takes no path: folder first
            be.key("Control", "l")
            time.sleep(0.8)
            be.type(os.path.dirname(path) + "/.")  # "/" alone completes to the first file
            be.key("Return")
            time.sleep(1.5)
            win = self.dialog_window()
            be.click(win["x"] + win["w"] - 220, win["y"] + win["h"] - 35)  # rename pencil
            time.sleep(0.8)
            be.key("Control", "a")
            be.type(os.path.basename(path))
            time.sleep(0.5)
            be.key("Return")
        else:
            if be.name == "kde" and save and not path.endswith(".png"):
                # "Automatically select filename extension" would append .png; KDE remembers the box.
                win = self.dialog_window()
                box = (win["x"] + 240, win["y"] + win["h"] - 54)
                if images.pixel(self.screen(), box[0] + 6, box[1])[0] < 215:  # ticked: light blue fill
                    be.click(*box)
                    time.sleep(0.5)
                be.click(win["x"] + 500, win["y"] + win["h"] - 123)  # back into the name field
                time.sleep(0.3)
            be.key("Control", "a")
            be.type(path)
            time.sleep(0.8)
            be.key("Return")
            if be.name == "gnome":  # the first Return only goes to the file
                time.sleep(1.5)
                if self.dialog_window():
                    be.key("Return")
        self.wait("file dialog closed", lambda: not self.dialog_window(), 10)
        time.sleep(1)
        self.settle()

    # --- notifications ------------------------------------------------------------
    def watch_notifications(self):
        """Record the Notify calls on the session bus from now on."""
        self.notify = os.path.join(self.env.tmp, "notify.log")
        rule = "type='method_call',interface='org.freedesktop.Notifications',member='Notify'"
        if os.path.exists(self.notify):
            os.unlink(self.notify)
        self.unit("e2e-notify", "/bin/sh", "-c", 'exec dbus-monitor --session "$0" > "$1"', rule, self.notify)
        # dbus-monitor loses its bus name when it has become a monitor, and prints that.
        self.until(lambda: "member=NameLost" in open(self.notify, errors="replace").read(), 0.7)

    def notify_calls(self):
        """The strings of each recorded Notify call."""
        try:
            with open(self.notify, errors="replace") as f:
                text = f.read()
        except (OSError, TypeError):
            return []
        calls = []
        for part in text.split("member=Notify")[1:]:
            calls.append(" | ".join(re.findall(r'string "(.*)"', part)))
        return calls

    def saved_notification(self, path):
        """Check that a "Saved" notification with the path was sent and is on the desktop."""
        def shown():
            banners = self.be.banners()
            if self.be.name == "gnome":  # the message tray has title and body
                return next((b for b in banners if "Saved" in b), None)
            # DyoSnap's popup is low; Plasma's "Unread Notification" summary (which it shows
            # instead when "Do Not Disturb" swallowed the popup) has a button and is taller:
            # 122 px, while DyoSnap's popup with a wrapped path is 108 px.
            return next((b for b in banners if int(b.split()[1].split("@")[0].split("x")[1]) <= 115), None)
        sent = next((c for c in self.notify_calls() if "Saved" in c), None)
        try:
            banner = self.wait("notification", shown, 4)
        except Stop:
            banner = None
        sent = sent or next((c for c in self.notify_calls() if "Saved" in c), None)
        short = path.replace(os.path.expanduser("~"), "~", 1)  # manual saves abbreviate it
        self.ok("notification sent with the path", bool(sent) and (path in sent or short in sent), " | ".join((sent or "none").split(" | ")[-2:]).replace(os.path.expanduser("~"), "~"))
        self.ok("notification shown", bool(banner), "yes" if banner else "no (not on the desktop)")

    # --- recording ----------------------------------------------------------------
    def recording(self):
        """The recorder is running (not while paused)."""
        return not run(["pgrep", "-f", "^[^ ]*ffmpeg .*/dyosnap/frames-"]).returncode

    def ffmpeg_count(self):
        return int(run(["pgrep", "-c", "-x", "ffmpeg"]).stdout or 0)

    def record_overlay(self):
        self.open_overlay("v")

    def wait_recording(self, timeout=12):
        start = time.time()
        self.wait("recorder running", self.recording, timeout)
        return time.time() - start

    def start_recording(self):
        """Overlay with the default frame, click Record. Returns the seconds until it ran."""
        self.record_overlay()
        self.be.click(*ui.RECORD["record"])
        return self.wait_recording()

    def stop_recording(self):
        self.be.key("Super", "Shift", "v")
        return self.after_recording()

    def after_recording(self, timeout=25):
        self.wait("recorder gone", lambda: not self.recording(), timeout)
        win = self.wait_window("video window", timeout)
        self.video_ready(1.5)
        return win

    def recorded_file(self):
        """The newest video, in the movie folder or still in the runtime folder."""
        found = [os.path.join(d, n) for d in (self.env.movies, self.env.runtime) for n in self.files(d)
                 if n.endswith(".mp4")]
        if not found:
            raise Stop("no video file")
        return max(found, key=os.path.getmtime)

    def drop_frame(self):
        """In the record overlay: a tiny new frame outside the default one is dropped,
        after which a drag anywhere draws a new frame."""
        self.be.drag(60, 60, 68, 66, steps=3)
        time.sleep(0.4)

    # --- clipboard ----------------------------------------------------------------
    def clip_is_image(self):
        return "image/png" in self.be.clip_types()

    def clip_bytes(self):
        return self.be.clip_get("image/png") if self.clip_is_image() else b""

    def clip(self):
        data = self.clip_bytes()
        return images.load(data) if data else None

    def clip_hash(self):
        data = self.clip_bytes()
        if not data:
            return None
        img = images.load(data)
        return hashlib.sha1(img.tobytes()).hexdigest()[:10] if img else None

    def clip_changed(self, before, timeout=10):
        """Wait for a new picture on the clipboard; returns it."""
        def new():
            h = self.clip_hash()
            return h and h != before and h
        self.wait("clipboard updated", new, timeout)
        return self.clip()

    def clip_kind(self):
        """'marker' (untouched), 'image WxH', 'text ...' or the types."""
        img = self.clip()
        if img:
            return "image %dx%d" % img.size
        text = self.be.clip_text()
        if text == self.marker:
            return "marker"
        return "text %r" % text[:80] if text else "empty"

    # --- files ----------------------------------------------------------------------
    def files(self, folder=None):
        folder = folder or self.env.save
        try:
            return sorted(os.listdir(folder))
        except OSError:
            return []

    def wait_file(self, folder, timeout=12):
        names = self.wait("a file in %s" % os.path.basename(folder), lambda: self.files(folder), timeout)
        path = os.path.join(folder, names[0])
        size = -1
        for _ in range(20):  # until it is written
            now = os.path.getsize(path) if os.path.exists(path) else -1
            if now > 0 and now == size:
                break
            size = now
            time.sleep(0.2)
        return path

    def video(self, path):
        """ffprobe values of a video."""
        p = run(["ffprobe", "-v", "error", "-show_entries",
                 "stream=codec_type,codec_name,width,height,avg_frame_rate:format=duration",
                 "-of", "json", path])
        data = json.loads(p.stdout or b"{}")
        out = {"codec": None, "w": 0, "h": 0, "fps": 0.0, "audio": None, "duration": 0.0}
        for s in data.get("streams", []):
            if s["codec_type"] == "video" and not out["codec"]:
                num, _, den = s.get("avg_frame_rate", "0/1").partition("/")
                out.update(codec=s["codec_name"], w=s["width"], h=s["height"],
                           fps=round(int(num) / max(1, int(den or 1)), 1))
            elif s["codec_type"] == "audio":
                out["audio"] = s["codec_name"]
        out["duration"] = float(data.get("format", {}).get("duration", 0))
        return out

    def frame(self, path, at=0.0, name="frame"):
        """One frame of a video as a picture; negative `at` counts from the end."""
        out = os.path.join(self.env.out, "%s-%s-%s.png" % (self.id, self.be.name, name))
        seek = ["-ss", str(at)] if at >= 0 else ["-sseof", str(at)]
        run(["ffmpeg", "-v", "error", "-y", *seek, "-i", path, "-frames:v", "1", "-update", "1", out], timeout=60)
        return images.load(out)

    # --- app health -------------------------------------------------------------------
    def app_log(self):
        try:
            with open(os.path.join(self.env.state, "dyosnap.log"), errors="replace") as f:
                f.seek(min(self.log_start, os.path.getsize(f.name)))
                return f.read()
        except OSError:
            return ""

    def log_size(self):
        try:
            return os.path.getsize(os.path.join(self.env.state, "dyosnap.log"))
        except OSError:
            return 0

    def log_from(self, offset):
        """The app log behind `offset`; all of it if the app has started it over."""
        try:
            with open(os.path.join(self.env.state, "dyosnap.log"), errors="replace") as f:
                f.seek(offset if offset <= os.path.getsize(f.name) else 0)
                return f.read()
        except OSError:
            return ""

    def health(self):
        if os.path.exists(os.path.join(self.env.state, "crash.log")):
            self.fails.append("crash.log written")
        if self.launched and not self.may_quit and not self.running():
            self.fails.append("DyoSnap exited (%s)" % (systemctl("show", "-P", "Result", "dyosnap") or "gone"))
        for line in self.app_log().splitlines():
            if re.search(r"(?i)error|warn|panic|fail|could not", line):
                self.env.log("  app log: " + line[:240])
