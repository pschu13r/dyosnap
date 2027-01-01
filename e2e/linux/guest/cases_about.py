"""ABOUT: the About tab. What it opens goes to a stand-in for xdg-open."""
import os
import shutil
import time

from common import fake_opener, open_settings, park
from framework import case

REPO = "https://github.com/pschu13r/dyosnap"


def about(c):
    opened = fake_opener(c)
    c.scene()
    c.launch()
    return opened, open_settings(c, "about")


@case("ABOUT-01")
def about01(c):
    c.open()
    s = open_settings(c, "about")
    s.shot("About")
    c.eyes("icon, DyoSnap, the version, the text, Website, Check for Updates, Report a Problem, the copyright "
           "line with the holder from README.md, 'Provided as is, without warranty.', Third-Party Licenses")


@case("ABOUT-02")
def about02(c):
    c.reset()
    opened, s = about(c)
    for count, name in enumerate(("website", "updates", "report"), 1):
        s.click(name, 1)
        c.until(lambda: len(opened()) >= count, 1)
    c.eq("opened", opened(), [REPO, REPO + "/releases", REPO + "/issues"])
    c.eyes("no browser in the VM: only the address handed to xdg-open was checked")


@case("ABOUT-03", timeout=200)
def about03(c):
    c.reset()
    opened, s = about(c)
    s.click("licenses", 1)
    c.until(opened, 1)
    c.eq("without the file", opened(), [REPO + "/blob/main/THIRD_PARTY_NOTICES.txt"])
    # A copy of the program with the file next to it, as in a package.
    folder = os.path.join(c.env.tmp, "installed")
    os.makedirs(folder, exist_ok=True)
    notices = os.path.join(folder, "THIRD_PARTY_NOTICES.txt")
    with open(notices, "w") as f:
        f.write("e2e notices\n")
    binary = c.env.bin
    c.cleanup(lambda: setattr(c.env, "bin", binary))
    c.env.bin = shutil.copy2(binary, os.path.join(folder, "dyosnap"))
    c.reset()
    opened, s = about(c)
    s.click("licenses", 1)
    c.until(opened, 1)
    c.eq("with the file", opened(), [notices])
    c.eyes("no text app is opened: only what xdg-open was given was checked")


@case("ABOUT-05")
def about05(c):
    c.keep_desktop()
    c.open()
    for dark in (False, True):
        c.be.set_dark(dark)
        s = open_settings(c, "about")
        s.shot("dark" if dark else "light")
    c.eyes("icon and texts readable in both; in dark a light blue camera on dark blue")
