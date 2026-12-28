#!/usr/bin/env python3
"""Makes KWin show the pointer in the headless session: asks KWin for an EIS socket and
hands it to keis, which keeps a pointer device attached."""
import os
import subprocess
import sys

from gi.repository import Gio, GLib

bus = Gio.bus_get_sync(Gio.BusType.SESSION)
res, fds = bus.call_with_unix_fd_list_sync(
    "org.kde.KWin", "/org/kde/KWin/EIS/RemoteDesktop", "org.kde.KWin.EIS.RemoteDesktop",
    "connectToEIS", GLib.Variant("(i)", (2,)), GLib.VariantType("(hi)"), 0, 5000, None, None)
fd = fds.get(res.unpack()[0])
keis = os.path.join(os.path.dirname(os.path.abspath(__file__)), "keis")
# Stay alive: KWin drops the EIS context when this D-Bus connection goes away.
sys.exit(subprocess.run([keis, str(fd)], pass_fds=[fd]).returncode)
