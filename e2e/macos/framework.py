"""Case registry and the helpers every case uses.

A case is a function with @case("ID"). It gets a Case object, brings the app into a known
state, acts, and records checks. The verdict follows from what was recorded:
  any failed check                -> fail
  c.eyes(...) used, checks fine   -> look
  checks only, all fine           -> pass
So use c.eyes() for every part of "Expected" that the shell did not check.

The scripts run on the host and drive the VM; paths such as "$HOME/..." are in the guest.
"""
import json
import os
import re
import shlex
import subprocess
import time

import images
import ui

CASES = {}
W, H = ui.SCREEN

APP = "/Applications/DyoSnap.app"
FFMPEG = APP + "/Contents/MacOS/ffmpeg"
CONFIG = "${HOME:?}/Library/Application Support/DyoSnap"
SAVE = "${HOME:?}/Pictures/DyoSnap"
MOVIES = "${HOME:?}/Movies"
RUNTIME = "${TMPDIR:?}/dyosnap"
LOGS = "${HOME:?}/Library/Logs/DyoSnap"
FILES = "$HOME/dyosnap-e2e/files"

# Colours of the backdrop (guest/backdrop.js) and of the default annotation colour.
BACK = (232, 232, 228)
SAND = (232, 217, 176)
RED_PATCH = (220, 40, 40)
GREEN = (30, 150, 60)
BLUE = (40, 90, 210)

# The area most cases drag: 500 x 260 points of plain sand (1001 x 521 pixels).
AREA = (260, 540, 760, 800)
AREA_PIXELS = (1000, 520)

# The VM has no GPU-backed OpenGL, a frame takes about 1.5 s, and for 6 to 10 s after the overlay
# opens eframe runs frames back to back. A press in that time reaches egui together with its
# release, so no drag is seen. Measured 2027-01-02; the app log has no per-frame line to wait for.
OVERLAY_SETTLE = 10.5
TRIES = 6  # for clicks and drags on the record overlay, which the VM loses often

SNAP_NAME = r"Snap \d{4}-\d\d-\d\d \d\d-\d\d-\d\d"


def case(cid, timeout=240):
    def add(fn):
        if cid in CASES:
            raise RuntimeError("case %s is defined twice" % cid)
        CASES[cid] = (fn, timeout)
        return fn
    return add


class Stop(Exception):
    """A step did not happen: the case fails with this reason."""


class Env:
    """What stays the same for all cases of a run."""

    def __init__(self, vm, out, tmp, log):
        self.vm = vm
        self.out = out
        self.tmp = tmp  # a folder on the host for temporary files
        self.log = log
        self.home = vm.sh('printf %s "$HOME"')


class Case:
    def __init__(self, cid, env):
        self.id = cid
        self.env = env
        self.vm = env.vm
        self.values = []
        self.fails = []
        self.to_see = []
        self.shots = []
        self.launched = False
        self.may_quit = False
        self.marker = "E2E-MARKER-" + cid
        self.cleanups = []  # run after the case, also after a failed one
        self.log_start = 0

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
        self.vm.sh('pkill -x dyosnap; for i in $(seq 1 50); do pgrep -x dyosnap >/dev/null || break; sleep 0.1; done\n'
                   'pkill -f "%s "; true' % FFMPEG)
        if self.running():
            raise Stop("dyosnap still runs after pkill")

    def clear_folders(self):
        # Never delete anything before the VM user's files are saved (main.py).
        self.vm.sh('[ -f "$G/backup/complete" ] || exit 1\n'
                   'mkdir -p "{save}" "{movies}"; chmod 755 "{save}" "{movies}"\n'
                   'find "{save}" -mindepth 1 -maxdepth 1 -exec chmod -R u+w {{}} + -exec rm -rf {{}} +\n'
                   'rm -f "{movies}"/*.mp4 "{movies}"/*.mov "{movies}"/*.gif\n'
                   'rm -rf "{runtime}"\n'
                   'rm -f "{config}/settings.json" "{config}"/latest-*\n'
                   'rm -f "{logs}/crash.log"\n'
                   'rm -f "$G/moving"; true'.format(save=SAVE, movies=MOVIES, runtime=RUNTIME, config=CONFIG,
                                                    logs=LOGS))

    def backdrop(self):
        """The known full screen picture behind everything (guest/backdrop.js)."""
        self.vm.sh('pgrep -f "guest/backdrop.js" >/dev/null || '
                   '{ nohup osascript -l JavaScript "$G/guest/backdrop.js" >/dev/null 2>&1 </dev/null & sleep 2; }')

    def moving(self, on=True):
        """Let the counter and the square of the backdrop move."""
        self.vm.sh('touch "$G/moving"' if on else 'rm -f "$G/moving"')
        self.pause(0.6)

    def reset(self, settings=None):
        """App stopped, empty save folders, default settings, a marker on the clipboard.
        `settings` holds the keys that differ from the defaults."""
        self.stop_app()
        self.vm.sh('pkill -x TextEdit; pkill -x Preview; pkill -x Safari; true')
        self.clear_folders()
        self.backdrop()
        self.write_settings(settings)
        self.log_start = int(self.vm.sh('stat -f %%z "%s/dyosnap.log" 2>/dev/null || echo 0' % LOGS))
        self.set_marker()

    def write_settings(self, settings=None):
        """Defaults plus `settings`; no welcome and no start window unless asked for."""
        data = dict({"welcomed": True, "show_start_window": False}, **(settings or {}))
        self.vm.sh('mkdir -p "%s"' % CONFIG)
        self.vm.put(json.dumps(data).encode(), CONFIG + "/settings.json")

    def settings(self):
        return json.loads(self.vm.sh('cat "%s/settings.json"' % CONFIG))

    def cleanup(self, fn):
        """Undo something a case changed outside DyoSnap's own folders."""
        self.cleanups.append(fn)

    def launch(self, *args):
        words = " --args " + " ".join(shlex.quote(a) for a in args) if args else ""
        self.vm.sh('open %s%s' % (APP, words))
        self.launched = True
        self.wait("DyoSnap process", self.running, 15)
        time.sleep(3)  # menu bar icon and shortcuts

    def restart(self):
        """Quit and start the app again, keeping settings and folders."""
        self.stop_app()
        self.launch()

    def open(self, settings=None, args=()):
        """reset, app."""
        self.reset(settings)
        self.launch(*args)

    def open_file(self, path):
        """`open -a DyoSnap file`: opens the file in the running app, or starts it."""
        self.vm.sh('open -a %s "%s"' % (APP, path))
        self.launched = True

    def running(self):
        return self.vm.sh("pgrep -x dyosnap >/dev/null && echo yes || true") == "yes"

    # --- input --------------------------------------------------------------------
    def input(self, *commands):
        self.vm.input(*commands)

    def key(self, *combos):
        words = []
        for combo in combos:
            words += ["key", combo]
        self.vm.input(*words)

    def type(self, text):
        self.vm.input("type", text)

    def hover_first(self, x, y):
        """Words that bring the pointer to a point a moment before a click or drag there: the
        app renders slowly in the VM and now and then loses one that starts as the pointer
        arrives. On the record overlay and the recording bar a click after a hover is
        swallowed by the tooltip: there the pointer waits beside the button (overlay), or not
        at all (bar, drags on the overlay)."""
        if any(w["title"].startswith(("Select area", "Recording")) for w in self.windows()):
            return []
        return ["move", int(x), int(y), "wait", 0.7]

    def click(self, x, y):
        words = self.hover_first(x, y)
        if not words and self.overlay():
            words = ["move", int(x), int(y) + 60, "wait", 1.5]
        self.vm.input(*words, "click", int(x), int(y))

    def move(self, x, y):
        self.vm.input("move", int(x), int(y))

    def drag(self, x1, y1, x2, y2, hold=()):
        """Drag with the modifiers of `hold`, which stay down long enough for slow frames."""
        words = self.hover_first(x1, y1)
        for m in hold:
            words += ["keydown", m]
        words += ["drag", int(x1), int(y1), int(x2), int(y2)]
        if hold:
            words += ["wait", 2]
        for m in hold:
            words += ["keyup", m]
        self.vm.input(*words)

    def pause(self, seconds):
        time.sleep(seconds)

    # --- waiting ------------------------------------------------------------------
    def wait(self, what, fn, timeout=10):
        end = time.time() + timeout
        while True:
            value = fn()
            if value:
                return value
            if time.time() > end:
                raise Stop("timeout %ds: %s" % (timeout, what))
            time.sleep(0.3)

    def settle(self, rect=None, tries=8):
        """Wait until the screen (or `rect`) stops changing. The menu bar is left out."""
        rect = rect or (0, 30, W, H)
        last = None
        for _ in range(tries):
            img = self.screen()
            if last is not None and images.differing(last, img, rect) == 0:
                return img
            last = img
            time.sleep(0.5)
        return last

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

    # --- evidence -----------------------------------------------------------------
    def screen(self):
        """A screenshot in points, for checks only (not kept)."""
        return images.load(self.vm.screenshot(), half=True)

    def shot(self, label=""):
        """Screenshot <ID>-macos[-n].png; returns it in points."""
        data = self.vm.screenshot()
        path = os.path.join(self.env.out, "%s-macos-%d.png" % (self.id, len(self.shots) + 1))
        with open(path, "wb") as f:
            f.write(data)
        self.shots.append(path)
        self.env.log("  shot %s %s" % (os.path.basename(path), label))
        return images.load(data, half=True)

    def keep(self, data, name):
        """Store a result file (clipboard, video frame) next to the screenshots."""
        path = os.path.join(self.env.out, "%s-macos-%s" % (self.id, name))
        with open(path, "wb") as f:
            f.write(data)
        return path

    # --- windows ------------------------------------------------------------------
    def windows(self):
        """DyoSnap's windows, front to back (without the menu bar menu)."""
        return [w for w in self.vm.windows() if w["owner"] == "DyoSnap" and w["h"] > 0]

    def no_window(self, timeout=10):
        self.wait("all DyoSnap windows gone", lambda: not self.app_windows() and not self.overlay(), timeout)

    def app_windows(self):
        """Editor, video, home, settings windows (not overlays, the recording bar or menus)."""
        return [w for w in self.windows() if w["layer"] == 0]

    def overlay(self):
        return next((w for w in self.windows() if w["title"].startswith("Select area")), None)

    def app_window(self):
        """The front editor, video or home window."""
        return next((w for w in self.app_windows() if "Settings" not in w["title"]
                     and w["w"] > 400 and w["h"] > 250), None)

    def settings_window(self):
        return next((w for w in self.app_windows() if "Settings" in w["title"]), None)

    def bar(self):
        """The recording bar."""
        return next((w for w in self.windows() if w["title"] == "Recording"), None)

    def frame_windows(self):
        return [w for w in self.windows() if w["title"].startswith("Recording area")]

    def log_count(self, text):
        return self.app_log().count(text)

    def open_overlay(self, combo="cmd+4"):
        """Press the shortcut and wait until the frozen screen is painted."""
        painted = self.log_count("frozen picture painted")
        self.key(combo)
        opened = time.time()
        self.wait("overlay after %s" % combo,
                  lambda: self.overlay() and self.log_count("frozen picture painted") > painted, 25)
        self.settle_overlay(opened)

    def settle_overlay(self, opened=None):
        """Wait until the overlay has stopped drawing (OVERLAY_SETTLE s after it opened, now if
        `opened` is not given). Press and click only after this."""
        time.sleep(max(0.0, (opened or time.time()) + OVERLAY_SETTLE - time.time()))

    def open_record_overlay(self):
        self.open_overlay("cmd+3")

    def drag_overlay(self, x1, y1, x2, y2):
        """Drag on the overlay. It loses a drag that comes right after it opened, so the
        pointer is moved first; a lost drag is repeated, but only if the app did not log the
        end of a drag."""
        seen = self.log_count("drag stopped")
        self.vm.input("move", int(x1) + 40, int(y1) + 20, "wait", 1, "move", int(x1), int(y1), "wait", 1)
        for attempt in (1, 2, 3):
            self.drag(x1, y1, x2, y2)
            try:
                self.wait("overlay gone", lambda: not self.overlay(), 8)
                return
            except Stop:
                if self.log_count("drag stopped") != seen:
                    break
                self.env.log("  note: drag %d did nothing" % attempt)
        self.wait("overlay gone", lambda: not self.overlay(), 20)

    def wait_window(self, what="editor window", timeout=20, quick=False):
        """`quick`: return as soon as the window is there, for a toast that is gone after 4 s."""
        win = self.wait(what, lambda: not self.overlay() and self.app_window(), timeout)
        if quick:
            return win
        time.sleep(1.5)
        win = self.app_window()
        if not win:
            raise Stop("%s closed again" % what)
        self.settle((win["x"], win["y"], win["x"] + win["w"], win["y"] + win["h"]))
        return win

    def capture(self, area=AREA, combo="cmd+4"):
        """Capture an area and wait for the editor; returns its window."""
        self.open_overlay(combo)
        self.drag_overlay(*area)
        win = self.wait_window()
        self.wait("picture on the clipboard", self.clip_is_image, 15)
        return win

    def full_shot(self):
        self.key("alt+cmd+6")
        win = self.wait_window(timeout=30)
        self.wait("picture on the clipboard", self.clip_is_image, 20)
        return win

    def editor(self, area=AREA, colour=SAND):
        """Capture an area of one colour and return the editor with the picture located."""
        win = self.capture(area)
        return ui.Editor(self, win, colour)

    def window_editor(self, colour=None, what="editor window"):
        """The editor that opened by other means; `colour` locates its picture."""
        win = self.wait_window(what)
        end = time.time() + 10
        while True:
            try:
                return ui.Editor(self, win, colour)
            except Stop:
                if time.time() > end:
                    raise
                time.sleep(0.7)
                win = self.app_window() or win

    def is_video_window(self, win):
        """The video window is wide and has a white play button at the bottom left."""
        r, g, b = self.screen().pixel(win["x"] + 39, win["y"] + win["h"] - 57)
        return win["w"] > 900 and r > 180 and g > 180 and b > 180

    # --- clipboard ----------------------------------------------------------------
    def set_marker(self):
        self.set_clip_text(self.marker)
        self.wait("marker on the clipboard", lambda: self.clip_text() == self.marker, 5)

    def set_clip_text(self, text):
        self.vm.sh("printf %%s %s | LANG=en_US.UTF-8 pbcopy" % shlex.quote(text))

    def set_clip_image(self, path):
        self.vm.sh('osascript -l JavaScript "$G/guest/probe.js" clip-image "%s"' % path)

    def clip_text(self):
        return self.vm.sh("LANG=en_US.UTF-8 pbpaste")

    def clip_info(self):
        """Types on the clipboard, one per line, plus "png pixels WxH" and 'text "..."'."""
        return self.vm.probe("clip")

    def clip_is_image(self):
        return "public.png " in self.clip_info()

    def clip_hash(self):
        out = self.vm.sh('f="$G/clip.png"; [ "$(osascript -l JavaScript "$G/guest/probe.js" clip-png "$f")" = written ] '
                         '&& shasum "$f" | cut -c1-10; true')
        return out or None

    def clip_bytes(self):
        return self.vm.get("$HOME/dyosnap-e2e/clip.png") if self.clip_hash() else b""

    def clip(self):
        """The picture on the clipboard (pixels), or None."""
        data = self.clip_bytes()
        return images.load(data) if data else None

    def clip_changed(self, before, timeout=20):
        """Wait for a new picture on the clipboard; returns it."""
        def new():
            h = self.clip_hash()
            return h and h != before and h
        self.wait("clipboard updated", new, timeout)
        return self.clip()

    def clip_kind(self):
        """'marker' (untouched), 'image WxH', 'text ...' or the types."""
        info = self.clip_info()
        m = re.search(r"png pixels (\d+x\d+)", info)
        if m:
            return "image " + m.group(1)
        text = self.clip_text()
        if text == self.marker:
            return "marker"
        return "text %r" % text[:80] if text else info.replace("\n", ", ")

    def textedit_paste(self):
        """Paste into a new rich text document of TextEdit and leave it open."""
        # An .rtfd document: TextEdit would ask before it puts a picture into a plain .rtf.
        self.vm.sh('f="$G/paste.rtfd"; rm -rf "${f:?}"; mkdir -p "$f"; printf "%s" "{\\\\rtf1\\\\ansi }" > "$f/TXT.rtf"; '
                   'open -F -a TextEdit "$f"')
        self.cleanup(lambda: self.vm.sh("pkill -x TextEdit; true"))
        self.wait("TextEdit window", lambda: any(w["owner"] == "TextEdit" and w["layer"] == 0
                                                 for w in self.vm.windows()), 15)
        time.sleep(1.5)
        self.key("cmd+v")
        time.sleep(2)
        return next(w for w in self.vm.windows() if w["owner"] == "TextEdit" and w["layer"] == 0)

    # --- files ----------------------------------------------------------------------
    def files(self, folder=SAVE):
        return sorted(n for n in self.vm.sh('ls -1A "%s" 2>/dev/null; true' % folder).split("\n") if n)

    def wait_file(self, folder=SAVE, pattern=None, timeout=15):
        """The first file of the folder (matching `pattern`) once it is written."""
        def found():
            return next((n for n in self.files(folder) if not pattern or re.fullmatch(pattern, n)), None)
        name = self.wait("a file %sin %s" % (pattern + " " if pattern else "", folder.rsplit("/", 1)[-1]),
                         found, timeout)
        path = "%s/%s" % (folder, name)
        size = None
        for _ in range(20):
            now = self.vm.sh('stat -f %%z "%s" 2>/dev/null; true' % path)
            if now not in ("", "0") and now == size:
                break
            size = now
            time.sleep(0.3)
        return path

    def short(self, path):
        return path.replace("${HOME:?}", "~").replace(self.env.home, "~")

    def checksum(self, path):
        return self.vm.sh('shasum "%s" | cut -c1-10' % path)

    def pixel_size(self, path):
        """'WxH' from sips."""
        out = self.vm.sh('sips -g pixelWidth -g pixelHeight "%s"' % path)
        return "x".join(re.findall(r"pixel(?:Width|Height): (\d+)", out))

    def file_type(self, path):
        return self.vm.sh('file -b "%s"' % path)

    def picture(self, path):
        """A picture file of the guest, decoded."""
        return images.load(self.vm.get(path))

    # --- recording ----------------------------------------------------------------
    def recording(self):
        """The recorder is running (not while paused)."""
        return self.vm.sh('pgrep -f "%s .*-f avfoundation" >/dev/null && echo yes || true' % FFMPEG) == "yes"

    def ffmpeg_count(self):
        return len(self.vm.sh("pgrep -x ffmpeg; true").split())

    def wait_recording(self, timeout=20):
        start = time.time()
        self.wait("recorder running", self.recording, timeout)
        self.wait("recording bar", self.bar, 10)
        return time.time() - start

    def start_recording(self):
        """Overlay with the default frame, click Record. Returns the seconds until it ran."""
        self.open_record_overlay()
        return self.click_record()

    def click_record(self, pos=None):
        """Click Record (at `pos`, else where the default frame has it) and wait for the
        recorder. The slow VM now and then loses a click on the overlay (egui drops a press and
        release that fall into frames too far apart): while the overlay stays, the click is
        repeated and noted in the log. Returns the seconds from the click that counted."""
        for attempt in range(1, TRIES + 1):
            self.click(*(pos or ui.RECORD["record"]))
            clicked = time.time()
            try:
                self.wait("overlay gone", lambda: not self.overlay(), 12)
            except Stop:
                self.env.log("  note: click %d on Record did nothing" % attempt)
                continue
            self.wait_recording()
            return time.time() - clicked
        raise Stop("Record does not take a click")

    def bar_click(self, name):
        bar = self.wait("recording bar", self.bar, 10)
        dx, dy = ui.BAR[name]
        self.click(bar["x"] + dx, bar["y"] + dy)

    def stop_recording(self, quick=False):
        self.bar_click("stop")
        return self.after_recording(quick=quick)

    def after_recording(self, timeout=40, quick=False):
        self.wait("recorder gone", lambda: not self.recording() and not self.bar(), timeout)
        win = self.wait_window("video window", timeout, quick)
        if not quick:
            time.sleep(2)
        return win

    def recorded_file(self):
        """The newest video, in the movie folder or still in the runtime folder."""
        path = self.vm.sh('ls -t "%s"/*.mp4 "%s"/screencast-*.mp4 2>/dev/null | head -1; true' % (MOVIES, RUNTIME))
        if not path:
            raise Stop("no video file")
        return path

    def video(self, path):
        """Values of a video, read with the ffmpeg inside the app."""
        text = self.vm.sh('"%s" -hide_banner -i "%s" 2>&1; true' % (FFMPEG, path))
        out = {"codec": None, "w": 0, "h": 0, "fps": 0.0, "audio": None, "duration": 0.0}
        m = re.search(r"Duration: (\d+):(\d+):([\d.]+)", text)
        if m:
            out["duration"] = int(m.group(1)) * 3600 + int(m.group(2)) * 60 + float(m.group(3))
        m = re.search(r"Video: (\w+).*?, (\d+)x(\d+)", text)
        if m:
            out.update(codec=m.group(1), w=int(m.group(2)), h=int(m.group(3)))
        m = re.search(r"Video: .*?([\d.]+) fps", text)
        if m:
            out["fps"] = float(m.group(1))
        m = re.search(r"Audio: (\w+)", text)
        if m:
            out["audio"] = m.group(1)
        return out

    def fetch_video(self, path):
        """Copy a video to the host; returns the host path."""
        local = os.path.join(self.env.tmp, "video.mp4")
        with open(local, "wb") as f:
            f.write(self.vm.get(path))
        return local

    def frame(self, local, at=0.0, name="frame"):
        """One frame of a video on the host (pixels); negative `at` counts from the end."""
        out = os.path.join(self.env.out, "%s-macos-%s.png" % (self.id, name))
        seek = ["-ss", str(at)] if at >= 0 else ["-sseof", str(at)]
        subprocess.run(["ffmpeg", "-v", "error", "-y", *seek, "-i", local, "-frames:v", "1", "-update", "1", out],
                       stdin=subprocess.DEVNULL, capture_output=True, timeout=60)
        img = images.load(out)
        if not img:
            raise Stop("no frame at %s s in the video" % at)
        return img

    # --- app health -------------------------------------------------------------------
    def app_log(self):
        return self.vm.sh('tail -c +%d "%s/dyosnap.log" 2>/dev/null; true' % (self.log_start + 1, LOGS))

    def health(self):
        if self.vm.sh('[ -f "%s/crash.log" ] && echo yes; true' % LOGS):
            self.fails.append("crash.log written")
        if self.launched and not self.may_quit and not self.running():
            self.fails.append("DyoSnap exited")
        for line in self.app_log().splitlines():
            if re.search(r" (WARN|ERROR) |panic", line):
                self.env.log("  app log: " + line[:240])
