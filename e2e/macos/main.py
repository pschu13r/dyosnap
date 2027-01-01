"""Started by run.sh on the host: main.py <vm> <DyoSnap.app> <out folder> ID...
Drives the VM; prints one line per case on stdout, everything else goes to out/run-macos.log."""
import fcntl
import glob
import importlib
import io
import os
import shutil
import signal
import sys
import tarfile
import tempfile
import time
import traceback

sys.dont_write_bytecode = True
HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)

import common  # noqa: E402
import framework  # noqa: E402
import images  # noqa: E402
import ui  # noqa: E402
from not_scripted import REASONS  # noqa: E402
from vm import VM  # noqa: E402

for name in sorted(glob.glob(os.path.join(HERE, "cases_*.py"))):
    importlib.import_module(os.path.basename(name)[:-3])


def fatal(message):
    print("ABORT " + message, flush=True)
    sys.exit(4)


GATE = ("CAP-01", "REC-02", "EDIT-01", "FILE-01")  # run first; one failing ends the run
STOP_AFTER = 4  # failures in a row that end the run


class Timeout(BaseException):  # not caught by the "except Exception" of a case
    pass


def on_alarm(*_):
    raise Timeout()


# The VM user's own files are copied aside before the first case and put back after the last
# one, or at the start of the next run after an aborted one.
RESTORE = r'''
C="${HOME:?}/Library/Application Support/DyoSnap"; S="${HOME:?}/Pictures/DyoSnap"
M="${HOME:?}/Movies"; B="${G:?}/backup"
if [ -f "$B/complete" ]; then
  for pair in "config|$C" "save|$S"; do
    name=${pair%%|*}; folder=${pair#*|}
    if [ -d "$folder" ]; then chmod -R u+w "$folder"; rm -rf "${folder:?}"; fi
    if [ -d "$B/$name" ]; then cp -Rp "$B/$name" "$folder"; fi
  done
  chmod 755 "$M"; rm -f "${M:?}"/*.mp4 "${M:?}"/*.mov "${M:?}"/*.gif
  if [ -d "$B/movies" ]; then find "$B/movies" -type f -exec cp -p {} "$M/" \; ; fi
  rm -rf "${B:?}"
fi
'''
BACKUP = RESTORE + r'''
set -e
rm -rf "${B:?}"; mkdir -p "$B/movies"
if [ -d "$C" ]; then cp -Rp "$C" "$B/config"; fi
if [ -d "$S" ]; then cp -Rp "$S" "$B/save"; fi
for f in "$M"/*.mp4 "$M"/*.mov "$M"/*.gif; do if [ -f "$f" ]; then cp -p "$f" "$B/movies/"; fi; done
touch "$B/complete"
'''


def archive(folder, name):
    """A tar of a folder."""
    data = io.BytesIO()
    with tarfile.open(fileobj=data, mode="w") as tar:
        tar.add(folder, arcname=name, filter=lambda i: None if "__pycache__" in i.name else i)
    return data.getvalue()


def install(vm, app):
    """Copy the guest scripts and the app under test into the VM."""
    vm.sh('pkill -x dyosnap; pkill -f "guest/backdrop.js"; mkdir -p "${G:?}"; rm -rf "${G:?}/guest" "${G:?}/files"; true')
    vm.raw('tar -C "$HOME/dyosnap-e2e" -xf -', archive(os.path.join(HERE, "guest"), "guest"))
    vm.raw('rm -rf %s && tar -C /Applications -xf -' % framework.APP, archive(app, "DyoSnap.app"), timeout=180)
    vm.sh('codesign --verify --deep --strict %s' % framework.APP, timeout=120)


def keep_awake(vm):
    """The guest locks itself when its display turns off, and a locked screen takes no input.
    Stops if it is locked already, else keeps the display on; returns the pid to kill."""
    if vm.sh('ioreg -n Root -d1 -a | grep -A1 IOConsoleLocked | grep -c "<true/>"; true') != "0":
        fatal("the guest screen is locked. Unlock it in the VM window and, under Lock Screen, set the "
              "password prompt and \"Turn display off\" to Never.")
    # -t ends it even after a run that could not clean up.
    return vm.sh("nohup caffeinate -dimsu -t 43200 >/dev/null 2>&1 </dev/null & echo $!")


def preflight(env):
    """One screen capture before the first case: without the permission every case would fail."""
    c = framework.Case("preflight", env)
    try:
        c.open()
        c.key("alt+cmd+6")
        c.wait("a captured picture", c.clip_is_image, 40)
        img = c.clip()
        if images.share(img, framework.BACK, (0, 100, img.width, img.height - 200)) < 0.4:
            raise framework.Stop("the captured picture does not show the backdrop")
    except Exception as e:
        c.shot("preflight")
        fatal("screen capture does not work (%s). Look at preflight-macos-1.png: DyoSnap may need the "
              "Screen Recording permission in the VM." % e)
    finally:
        finish(c)


def finish(c):
    while c.cleanups:
        try:
            c.cleanups.pop()()
        except Exception as e:
            c.env.log("  cleanup: %s" % e)
    for step in (lambda: c.input("keyup", "shift", "keyup", "cmd", "keyup", "alt"), c.stop_app):
        try:
            step()
        except Exception as e:
            c.env.log("  cleanup: %s" % e)


def run_case(env, cid):
    fn, limit = framework.CASES[cid]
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
    except Exception as e:
        c.fails.append("could not check the app's state: %s" % str(e)[:160])
    finally:
        finish(c)
    env.log("case %s took %.0f s" % (cid, time.time() - start))
    if len(c.shots) == 1:  # <ID>-macos.png; -1, -2 ... only when there are several
        single = os.path.join(env.out, "%s-macos.png" % cid)
        os.replace(c.shots[0], single)
        c.shots[0] = single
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
        with open(os.path.join(env.out, "look-macos.txt"), "a") as f:
            f.write("".join(os.path.basename(s) + "\n" for s in c.shots))
    return verdict, " ".join(text.replace(env.home, "~").replace("${HOME:?}", "~").split())


def run_retrying(env, cid):
    """A failed case runs once more, from a fresh start. Passing on that try is its own verdict
    (never a plain pass); failing again is a fail with both reasons."""
    verdict, first = run_case(env, cid)
    if verdict != "fail":
        return verdict, first
    env.log("retry %s: the first try failed: %s" % (cid, first))
    stem = "%s-macos" % cid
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
    if len(sys.argv) < 5:
        fatal("usage: main.py <vm> <DyoSnap.app> <out folder> ID...")
    name, app, out, ids = sys.argv[1], sys.argv[2], sys.argv[3], sys.argv[4:]
    logfile = open(os.path.join(out, "run-macos.log"), "w", buffering=1)
    home = ""

    def log(text):
        text = str(text).replace(os.path.expanduser("~"), "~")
        logfile.write((text.replace(home, "~") if home else text) + "\n")

    def line(cid, verdict, text):
        print("%s %s  %s" % (cid, verdict, text), flush=True)
        log("RESULT %s %s  %s" % (cid, verdict, text))

    def stop(reason):
        print("ABORT " + reason, flush=True)
        log("ABORT " + reason)

    def unscripted(cid):
        return None if cid in framework.CASES else REASONS.get(cid, "no script yet")

    if all(unscripted(cid) for cid in ids):
        for cid in ids:
            line(cid, "not scripted", unscripted(cid))
        return 0

    lock = open(os.path.join(tempfile.gettempdir(), "dyosnap-e2e-%s.lock" % name), "w")
    try:
        fcntl.flock(lock, fcntl.LOCK_EX | fcntl.LOCK_NB)
    except OSError:
        fatal("another run of these scripts uses this VM")
    if not os.path.isfile(os.path.join(app, "Contents/MacOS/dyosnap")):
        fatal("no DyoSnap.app at DYOSNAP_APP; build one with scripts/bundle.sh")

    tmp = tempfile.mkdtemp(prefix="dyosnap-e2e-")
    signal.signal(signal.SIGALRM, on_alarm)
    for sig in (signal.SIGTERM, signal.SIGHUP):
        signal.signal(sig, lambda *_: sys.exit(130))
    vm = VM(name)
    try:
        env = framework.Env(vm, out, tmp, log)
        home = env.home
        awake = keep_awake(vm)
        install(vm, app)
        common.make_files(os.path.join(tmp, "files"))
        vm.raw('tar -C "$HOME/dyosnap-e2e" -xf -', archive(os.path.join(tmp, "files"), "files"))
        if vm.input("size") != "%d %d" % ui.SCREEN:
            fatal("the guest screen is not %dx%d points" % ui.SCREEN)
        version = vm.sh('%s/Contents/MacOS/dyosnap --version' % framework.APP)
        log("run %s %s %s" % (time.strftime("%F %T"), name, version))
        vm.sh(BACKUP, timeout=300)
    except Exception as e:
        log(traceback.format_exc())
        fatal("could not prepare the VM: %s" % e)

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
        try:
            vm.sh('pkill -x dyosnap; pkill -f "guest/backdrop.js"; rm -f "${G:?}/moving"; sleep 1; true')
            vm.sh(RESTORE, timeout=300)
            vm.sh("kill %d 2>/dev/null; true" % int(awake))
        except Exception as e:
            print("ABORT could not restore the VM user's files (the next run does it): %s" % e, flush=True)
        shutil.rmtree(tmp, ignore_errors=True)
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
