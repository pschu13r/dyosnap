"""PER: portal dialogs. Only the one that changes nothing the desktop remembers."""
import os
import shutil
import time

from common import home_window, park
from framework import case


def share_dialog(c):
    return next((w for w in c.be.windows() if w["title"] not in ("E2E scene", "")
                 and "dyosnap" not in w["cls"].lower() and w["kind"] != "notification"
                 and w["cls"] != "plasmashell" and w["w"] > 0), None)


@case("PER-08", timeout=200)
def per08(c):
    c.open()
    tokens = [os.path.join(c.env.config, n) for n in ("screencast-shares", "screencast-token")]
    kept = {p: open(p, "rb").read() for p in tokens if os.path.exists(p)}

    def put_back():
        for path, data in kept.items():
            with open(path, "wb") as f:
                f.write(data)

    c.cleanup(put_back)
    c.stop_app()
    for path in kept:
        os.unlink(path)
    c.launch()
    for key, name in (("c", "screenshot"), ("c", "screenshot again"), ("v", "record")):
        for _ in range(3):
            if c.windows():
                c.be.key("Control", "w")
                time.sleep(0.8)
        c.be.key("Super", "Shift", key)
        c.wait("sharing dialog (%s)" % name, lambda: share_dialog(c), 12)
        time.sleep(1.5)
        c.shot("dialog, %s" % name)
        c.be.key("Escape")
        c.wait("dialog closed", lambda: not share_dialog(c), 8)
        c.wait("DyoSnap window", lambda: home_window(c), 10)
        time.sleep(0.7)
        c.shot("after cancel, %s" % name)
        c.ok("no crash (%s)" % name, c.running())
    c.eyes("toast 'Could not read the screen. Allow DyoSnap to take screenshots when your desktop asks.'")
