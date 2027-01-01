#!/usr/bin/env python3
"""Runs inside the VM, started by run.sh: main.py <gnome|kde> <dyosnap binary> ID...
Prints one line per case on stdout; everything else goes to out/run-<desktop>.log."""
import fcntl
import glob
import importlib
import json
import os
import shutil
import signal
import subprocess
import sys
import time
import traceback

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import framework  # noqa: E402
from not_scripted import REASONS  # noqa: E402

for name in sorted(glob.glob(os.path.join(HERE, "cases_*.py"))):
    importlib.import_module(os.path.basename(name)[:-3])


def fatal(message):
    print("ABORT " + message, flush=True)
    sys.exit(4)


GATE = ("CAP-01", "REC-02", "EDIT-01", "FILE-01")  # run first; one failing ends the run
STOP_AFTER = 4  # failures in a row that end the run


class Timeout(Exception):
    pass


def on_alarm(*_):
    raise Timeout()


def make_files(folder):
    """The test files the cases open."""
    from PIL import Image, ImageDraw
    os.makedirs(folder, exist_ok=True)

    def picture(name, size, colour, **save):
        img = Image.new("RGB", size, colour)
        d = ImageDraw.Draw(img)
        d.rectangle((size[0] // 4, size[1] // 4, size[0] // 2, size[1] // 2), fill=(255, 255, 255))
        d.text((size[0] // 4 + 8, size[1] // 4 + 8), "DyoSnap test file", fill=(0, 0, 0))
        img.save(os.path.join(folder, name), **save)

    picture("test.png", (800, 600), framework.SAND)
    picture("other.png", (640, 480), framework.GREEN)
    picture("photo.jpg", (600, 400), framework.GREY, quality=95)
    with open(os.path.join(folder, "x.png"), "w") as f:
        f.write("this is a text file, not a picture\n")
    clip = os.path.join(folder, "clip.mp4")
    if not os.path.exists(clip):
        subprocess.run(["ffmpeg", "-v", "error", "-y", "-f", "lavfi", "-i", "testsrc=size=1280x720:rate=30",
                        "-f", "lavfi", "-i", "sine", "-t", "10", "-pix_fmt", "yuv420p", clip], check=True)


def desktop_file(env):
    return os.path.join(env.work, "desktop-%s.json" % env.be.name)


def restore_desktop(env):
    """Put back the desktop settings that cases change (shortcuts, appearance, extensions)."""
    path = desktop_file(env)
    if not os.path.exists(path):
        return
    with open(path) as f:
        env.be.set_desktop_state(json.load(f))
    os.unlink(path)


def backup(env):
    """Keep the VM user's settings and pictures. An aborted run is restored first."""
    restore(env)
    restore_desktop(env)
    with open(desktop_file(env) + ".tmp", "w") as f:
        json.dump(env.be.desktop_state(), f)
    os.replace(desktop_file(env) + ".tmp", desktop_file(env))
    root = os.path.join(env.work, "backup")
    shutil.rmtree(root, ignore_errors=True)
    os.makedirs(root)
    for name, folder in (("config", env.config), ("save", env.save), ("movies", env.movies)):
        if os.path.isdir(folder):
            shutil.copytree(folder, os.path.join(root, name), symlinks=True)
    if os.path.exists(env.autostart):  # Launch at login writes and removes it
        shutil.copy2(env.autostart, os.path.join(root, "autostart"))
    open(os.path.join(root, "complete"), "w").close()


def restore(env):
    root = os.path.join(env.work, "backup")
    if not os.path.exists(os.path.join(root, "complete")):
        return
    for name, folder in (("config", env.config), ("save", env.save), ("movies", env.movies)):
        saved = os.path.join(root, name)
        # Screen share tokens made during the run stay, else the desktop asks again.
        keep = {}
        if name == "config":
            for token in ("screencast-shares", "screencast-token"):
                path = os.path.join(folder, token)
                if os.path.exists(path):
                    with open(path, "rb") as f:
                        keep[token] = f.read()
        if os.path.isdir(folder):
            for sub, _, _ in os.walk(folder):
                os.chmod(sub, 0o755)
            shutil.rmtree(folder)
        if os.path.isdir(saved):
            shutil.copytree(saved, folder, symlinks=True)
        for token, data in keep.items():
            os.makedirs(folder, exist_ok=True)
            with open(os.path.join(folder, token), "wb") as f:
                f.write(data)
    if os.path.exists(env.autostart):
        os.unlink(env.autostart)
    if os.path.exists(os.path.join(root, "autostart")):
        os.makedirs(os.path.dirname(env.autostart), exist_ok=True)
        shutil.copy2(os.path.join(root, "autostart"), env.autostart)
    shutil.rmtree(root)


def preflight(env):
    """One screen capture before the first case: a portal dialog would fail every case."""
    c = framework.Case("preflight", env)
    try:
        c.open()
        env.be.key("Super", "Shift", "f")
        c.wait("a captured picture", c.clip_is_image, 12)
    except Exception as e:
        c.shot("preflight")
        fatal("screen capture does not work (%s). Look at preflight-%s-1.png: a portal dialog may wait "
              "for a confirmation." % (e, env.be.name))
    finally:
        finish(c)


def finish(c):
    while c.cleanups:
        try:
            c.cleanups.pop()()
        except Exception as e:
            c.env.log("  cleanup: %s" % e)
    # No pause after the input session: the next case starts the test picture and the app first.
    for step in (c.be.release_all, lambda: c.be.input_close(pause=0), c.stop_app, c.stop_helpers):
        try:
            step()
        except Exception as e:
            c.env.log("  cleanup: %s" % e)


def run_case(env, cid):
    fn, _, limit = framework.CASES[cid]
    c = framework.Case(cid, env)
    env.log("== %s %s" % (cid, time.strftime("%T")))
    start = time.time()
    signal.alarm(limit)
    try:
        fn(c)
        if not c.fails and not c.values and not c.to_see:
            c.fails.append("the script checked nothing")
    except framework.Stop as e:
        c.fails.append(str(e))
    except Timeout:
        c.fails.append("timeout: case took more than %d s" % limit)
    except Exception as e:
        env.log(traceback.format_exc())
        c.fails.append("script error: %s: %s" % (type(e).__name__, str(e)[:160]))
    finally:
        signal.alarm(0)
    if c.fails:
        try:
            c.shot("on failure")
        except Exception as e:
            env.log("  no failure picture: %s" % e)
    try:
        c.health()
    finally:
        finish(c)
    env.log("case %s took %.0f s" % (cid, time.time() - start))
    if c.fails:
        verdict, text = "fail", "; ".join(c.fails)
        if c.shots:
            text += " [%s]" % os.path.basename(c.shots[-1])
    elif c.to_see:
        verdict = "look"
        text = "; ".join(c.values + ["EYES: " + "; ".join(c.to_see)])
    else:
        verdict, text = "pass", "; ".join(c.values)
    if verdict == "look":
        with open(os.path.join(env.out, "look-%s.txt" % env.be.name), "a") as f:
            f.write("".join(os.path.basename(s) + "\n" for s in c.shots))
    return verdict, " ".join(text.replace(os.path.expanduser("~"), "~").split())


def run_retrying(env, cid):
    """A failed case runs once more, from a fresh start. Passing on that try is its own verdict
    (never a plain pass); failing again is a fail with both reasons."""
    verdict, first = run_case(env, cid)
    if verdict != "fail":
        return verdict, first
    env.log("retry %s: the first try failed: %s" % (cid, first))
    stem = "%s-%s" % (cid, env.be.name)
    for name in os.listdir(env.out):  # keep the pictures of the first try
        if name.startswith(stem):
            os.replace(os.path.join(env.out, name), os.path.join(env.out, name.replace(stem, stem + "-try1", 1)))
    first = first.replace(stem, stem + "-try1")
    verdict, text = run_case(env, cid)
    if verdict == "pass":
        return "passed-on-second-try", "%s (first try: %s)" % (text, first)
    if verdict == "look":
        return "look", "%s (second try; the first failed: %s)" % (text, first)
    return "fail", "%s (first try: %s)" % (text, first)


def main():
    if len(sys.argv) < 4 or sys.argv[1] not in ("gnome", "kde"):
        fatal("usage: main.py <gnome|kde> <binary> ID...")
    desktop, binary, ids = sys.argv[1], os.path.expanduser(sys.argv[2]), sys.argv[3:]

    def line(cid, verdict, text):
        print("%s %s  %s" % (cid, verdict, text), flush=True)
        log("RESULT %s %s  %s" % (cid, verdict, text))

    work = os.path.expanduser("~/dyosnap-e2e")
    out = os.path.join(work, "out")
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out)
    logfile = open(os.path.join(out, "run-%s.log" % desktop), "w", buffering=1)

    def log(text):
        logfile.write(str(text).replace(os.path.expanduser("~"), "~") + "\n")

    def stop(reason):
        print("ABORT " + reason, flush=True)
        log("ABORT " + reason)

    def unscripted(cid):
        if cid in framework.CASES and desktop not in framework.CASES[cid][1]:
            return "%s only, nothing to run here" % " and ".join(framework.CASES[cid][1]).upper()
        if cid not in framework.CASES:
            return REASONS.get(cid, "no script yet")
        return None

    if all(unscripted(cid) for cid in ids):
        for cid in ids:
            line(cid, "not scripted", unscripted(cid))
        return 0

    lock = open(os.path.join(work, "lock"), "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        fatal("another run of these scripts is active in this VM")
    if not os.access(binary, os.X_OK):
        fatal("no executable at the DYOSNAP_BIN path")
    # Only our own app may run: the unit we start, never one somebody else started.
    if not subprocess.run(["pgrep", "-x", "dyosnap"], capture_output=True).returncode \
            and subprocess.run(["systemctl", "--user", "-q", "is-active", "dyosnap"]).returncode:
        fatal("a DyoSnap that these scripts did not start is running in the VM")

    if desktop == "gnome":
        from gnome import Gnome as Desktop
    else:
        from kde import Kde as Desktop
    be = Desktop(os.path.dirname(HERE))
    env = framework.Env(be, binary, work, log)
    os.makedirs(env.tmp, exist_ok=True)
    signal.signal(signal.SIGALRM, on_alarm)
    for sig in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, lambda *_: sys.exit(130))
    try:
        be.ensure_session(log)
        picture = os.path.join(env.tmp, "first.png")
        be.screenshot(picture)
        from PIL import Image
        if Image.open(picture).size != framework.SCREEN:
            fatal("the screen is not %dx%d" % framework.SCREEN)
    except Exception as e:
        log(traceback.format_exc())
        fatal("could not start the %s session: %s" % (desktop, e))

    version = subprocess.run([binary, "--version"], capture_output=True, text=True).stdout.strip()
    log("run %s %s %s" % (time.strftime("%F %T"), desktop, version))
    make_files(env.files)
    backup(env)
    failed = row = 0
    try:
        preflight(env)
        for cid in [i for i in GATE if i in ids] + [i for i in ids if i not in GATE]:
            reason = unscripted(cid)
            if reason:
                line(cid, "not scripted", reason)
                continue
            verdict, text = run_retrying(env, cid)
            line(cid, verdict, text)
            if verdict != "fail":
                row = 0
                continue
            failed += 1
            row += 1
            if cid in GATE:
                stop("basics broke: %s failed, the rest of the run is not worth it" % cid)
                break
            if row >= STOP_AFTER:
                stop("%d cases failed in a row" % row)
                break
    finally:
        restore(env)
        restore_desktop(env)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
