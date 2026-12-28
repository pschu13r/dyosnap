"""The test VM: commands, files, input and screenshots over Lima's SSH connection.
Nothing here touches the Mac the scripts run on."""
import os
import shlex
import subprocess

GUEST = "$HOME/dyosnap-e2e"  # in the guest


class GuestError(Exception):
    pass


class VM:
    def __init__(self, name):
        self.name = name
        home = os.environ.get("LIMA_HOME", os.path.expanduser("~/.lima"))
        self.ssh = ["ssh", "-F", os.path.join(home, name, "ssh.config"), "lima-" + name]

    def raw(self, command, data=None, timeout=60, check=True):
        """One command in the guest; returns its output as bytes."""
        try:
            p = subprocess.run(self.ssh + [command], input=data, capture_output=True, timeout=timeout,
                               stdin=subprocess.DEVNULL if data is None else None)
        except subprocess.TimeoutExpired:
            raise GuestError("no answer from the guest within %d s: %s" % (timeout, command[:80]))
        if check and p.returncode:
            raise GuestError("guest command failed (%d): %s" % (p.returncode, p.stderr.decode(errors="replace")[-200:]))
        return p.stdout

    def sh(self, script, timeout=60, check=True):
        """A bash script in the guest; G is the folder of the scripts there."""
        data = ('G="%s"\n%s\n' % (GUEST, script)).encode()
        return self.raw("bash -s", data, timeout, check).decode(errors="replace").strip()

    def put(self, data, path):
        """Write a file in the guest; `path` may start with $HOME."""
        self.raw('cat > "%s"' % path, data)

    def get(self, path):
        return self.raw('cat "%s"' % path, timeout=120)

    def _js(self, script, args, timeout=400):
        words = " ".join(shlex.quote(str(a)) for a in args)
        return self.sh('osascript -l JavaScript "$G/guest/%s" %s' % (script, words), timeout=timeout)

    def input(self, *commands):
        """Mouse and keyboard input in the guest, see guest/input.js."""
        return self._js("input.js", commands)

    def probe(self, *args):
        return self._js("probe.js", args)

    def screenshot(self):
        """The guest screen as PNG bytes (without the mouse pointer)."""
        data = self.raw('f="%s/screen.png"; screencapture -x "$f" && cat "$f"' % GUEST)
        if not data.startswith(b"\x89PNG"):
            raise GuestError("no screenshot (Screen Recording permission of the SSH shell?)")
        return data

    def windows(self):
        """Windows on the guest screen, front to back."""
        out = []
        for line in self.probe("windows").splitlines():
            owner, rest = line.split("|", 1)
            title, layer, bounds = rest.rsplit("|", 2)
            x, y, w, h = (int(float(v)) for v in bounds.split())
            out.append({"owner": owner, "title": title, "layer": int(layer), "x": x, "y": y, "w": w, "h": h})
        return out
