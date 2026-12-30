# DyoSnap on Linux

DyoSnap runs on Wayland desktops. X11 is not supported. It is tested on GNOME and KDE
Plasma. For the quick install, see the [README](../README.md#linux).

## Install

**Ubuntu, Debian, Fedora:** add the DyoSnap repository (signed with its own key) and install
from there. Updates then arrive with your normal system updates (`apt upgrade`,
`dnf upgrade`). The commands are in the [README](../README.md#linux). With the repository
added, GNOME Software and KDE Discover also find DyoSnap by search and under Graphics.

To update DyoSnap only:

```bash
# Ubuntu, Debian
sudo apt update && sudo apt install --only-upgrade dyosnap

# Fedora
sudo dnf upgrade dyosnap
```

On Fedora, see the ffmpeg note under [Dependencies](#dependencies).

### Without the repository

Download the package for your system from
[Releases](https://github.com/pschu13r/dyosnap/releases) (`x86_64`/`amd64` for most PCs,
`aarch64`/`arm64` for ARM):

- **Ubuntu, Debian:** `dyosnap_<version>-1_<arch>.deb`, then
  `sudo apt install ./dyosnap_<version>-1_<arch>.deb`. This also installs ffmpeg.
- **Fedora, openSUSE:** `dyosnap-<version>-1.<arch>.rpm`, then
  `sudo dnf install ./dyosnap-<version>-1.<arch>.rpm` (openSUSE: `sudo zypper install …`).
- **Other distributions:** `DyoSnap-<version>-linux-<arch>.tar.gz`. Unpack it anywhere and
  start `dyosnap`. On first start it adds itself to your app list
  (`~/.local/share/applications`).

The .deb and .rpm add the repository too, so you get updates the same way. To opt out,
delete `/etc/apt/sources.list.d/dyosnap.sources` (Ubuntu, Debian) or run
`sudo dnf config-manager setopt dyosnap.enabled=0` (Fedora; a deleted repo file would come
back with the next update).

Switching from the tarball to the .deb or .rpm: start `dyosnap` once from a terminal. It
removes the tarball's app list entry, which would otherwise keep starting the old version.
Then delete the unpacked tarball folder.

## Dependencies

With the repository or the .deb and .rpm, there is nothing to install by hand: the
packages bring ffmpeg, and on Fedora with GNOME also the tray extension. Portals and
PipeWire come with your desktop. You only need this list for the tarball, or to check a
setup.

- **ffmpeg** for recordings, with x264 (preferred) or OpenH264 (fallback). To check, run
  `ffmpeg -encoders | grep -E 'libx264|libopenh264'`.
  - Ubuntu, Debian: `sudo apt install ffmpeg` (the .deb does this for you)
  - Fedora: the default `ffmpeg-free` works too. DyoSnap then records with OpenH264, which
    makes larger files (about 4 to 5 times). For smaller files, enable
    [RPM Fusion](https://rpmfusion.org/Configuration), then run
    `sudo dnf swap ffmpeg-free ffmpeg --allowerasing`.
  - Arch: `sudo pacman -S ffmpeg`
  - openSUSE: the ffmpeg from [Packman](https://en.opensuse.org/Additional_package_repositories#Packman)
- **xdg-desktop-portal** with a backend for your desktop, and **PipeWire**. Most Wayland
  desktops have both. Global shortcuts need GNOME 48+ or KDE Plasma 6.
- **On GNOME:** the AppIndicator extension for the tray icon (Ubuntu has it). The rpm
  installs it on Fedora. Without a tray icon DyoSnap shows its window with a hint, and the
  hint offers to turn the extension on ("Turn on"). If GNOME has not loaded it yet, DyoSnap
  adds it to the extensions GNOME loads and offers to log out. You can also turn on
  "AppIndicator and KStatusNotifierItem Support" in Extensions yourself. The icon appears
  without restarting DyoSnap.
- **Version:** `dyosnap --version` (or `-V`) prints the installed version.

## First start

Wayland lets no app read the screen or catch keys on its own, so DyoSnap asks the desktop
through its portals. Your desktop asks you once for each:

- **Screen sharing**: for screenshots and recordings. Choose all your screens (on KDE
  the tiles, or **Share full Workspace**) and keep **Remember this selection**. DyoSnap
  remembers it per screen layout, so the desktop asks again only for a new one (another
  monitor, another desk).
- **Global shortcuts**: confirm the keys. To change them later, use your desktop's settings
  (GNOME: **Settings › Apps › DyoSnap**, KDE: **System Settings › Keyboard › Shortcuts**).

The start window shows at every start except at login; you can turn it off there ("Show
this window at every start") or in Settings › General ("Show start window at launch").
Without a tray icon it always opens, with a hint.

## Differences between macOS and Linux desktops

|                      | macOS                          | KDE Plasma                     | GNOME                                |
|----------------------|--------------------------------|--------------------------------|--------------------------------------|
| Capture Window       | Click the highlighted window   | Click the highlighted window   | The desktop's own picker             |
| Start a recording    | Click Record, starts at once   | Click Record, starts at once   | Click Record, then a 3 s countdown   |
| While recording      | Red frame and recording pill   | Red frame and control bar      | Tray icon only                       |
| Capture mouse clicks | Yes                            | No                             | No                                   |

The windows have the same design on macOS and Linux.

Capture Area works as on macOS: the screen freezes, you drag a frame, and when you let go
the picture is taken (and copied). No button, no Enter.

- **Several screens:** every screen freezes in its own window. Only the screen with the
  mouse is gray, and the gray follows the mouse. A frame can't reach across two screens.
  Capture Fullscreen and Timed Capture take the screen with the mouse.
- **Capture Window:** only KDE Plasma tells apps where windows are. Other desktops use their
  own picker. GNOME may ask once whether DyoSnap may take screenshots.
- **Recording:** stop or pause it with the shortcut, the tray icon or, on KDE, the control
  bar below the red frame. The tray icon shows a red dot with a ring that fills once a
  minute, orange while paused. Its tooltip shows the exact time.
- **Mouse clicks:** Wayland tells no app about clicks in other windows.

For building on Linux, see [Build from source](../CONTRIBUTING.md#build-from-source).
