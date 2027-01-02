"""ABOUT: the About tab of the Settings window."""
import re

from cases_pref import tab_selected
from common import open_settings
from framework import APP, case


@case("ABOUT-01")
def about01(c):
    c.open()
    win = open_settings(c, "about")
    c.ok("Settings opens on About", c.until(lambda: tab_selected(c, win, "about"), 6))
    version = c.vm.sh("%s/Contents/MacOS/dyosnap --version" % APP)
    c.ok("version of the build under test", re.fullmatch(r"DyoSnap \d+\.\d+\.\d+\S*", version) is not None,
         version)
    c.move(20, 620)
    c.shot("About")
    c.eyes("icon, 'DyoSnap', 'Version <as above>', the text, Website, Check for Updates, Report a Problem, the "
           "copyright line with the holder from README.md, 'Provided as is, without warranty.', Third-Party Licenses")
