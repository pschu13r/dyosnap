#!/bin/bash
# Starts a headless KDE Plasma 6 Wayland session with one virtual 1920x1080 monitor.
# Stops GNOME first. For the test VM only: KWin runs without permission checks, so that
# the test tools can send input and take screenshots.
set -e
HERE=$(cd "$(dirname "$0")" && pwd)
BIN_DIR=${1:?usage: kde-up.sh <folder with keis and kcursor.py>}
D=wayland-0

systemctl --user stop dyosnap gnome-headless xdg-portal-gnome-manual xdg-desktop-portal 2>/dev/null || true
"$HERE/kde-down.sh" 2>/dev/null || true
pgrep -u "$(id -u)" . >"$XDG_RUNTIME_DIR/e2e-kde.before"  # for kde-down.sh

export WAYLAND_DISPLAY=$D XDG_CURRENT_DESKTOP=KDE XDG_SESSION_DESKTOP=KDE XDG_SESSION_TYPE=wayland
export KDE_FULL_SESSION=true KDE_SESSION_VERSION=6 QT_QPA_PLATFORM=wayland XDG_MENU_PREFIX=plasma-
export KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1
# Without trailing slashes, else KService finds no apps.
export XDG_DATA_DIRS=/usr/local/share:/usr/share:/var/lib/snapd/desktop
VARS=(WAYLAND_DISPLAY XDG_CURRENT_DESKTOP XDG_SESSION_DESKTOP XDG_SESSION_TYPE KDE_FULL_SESSION KDE_SESSION_VERSION QT_QPA_PLATFORM XDG_MENU_PREFIX XDG_DATA_DIRS KWIN_WAYLAND_NO_PERMISSION_CHECKS KWIN_SCREENSHOT_NO_PERMISSION_CHECKS)
systemctl --user import-environment "${VARS[@]}"
dbus-update-activation-environment --systemd "${VARS[@]}"
E=()
for v in "${VARS[@]}"; do E+=(-E "$v"); done

kwriteconfig6 --file kscreenlockerrc --group Daemon --key Autolock false
kwriteconfig6 --file kscreenlockerrc --group Daemon --key LockOnResume false

systemctl --user start pipewire pipewire-pulse wireplumber
pw-cli ls Node 2>/dev/null | grep -q 'node.name = "dummy-sink"' || pw-cli create-node adapter \
  '{ factory.name=support.null-audio-sink node.name=dummy-sink node.description="Speakers" media.class=Audio/Sink audio.position=[FL FR] object.linger=true }' >/dev/null

# No GPU: vgem gives KWin a render node, without it ScreenShot2 is cancelled.
[ -e /dev/dri/renderD128 ] || sudo -n modprobe vgem
{ [ -r /dev/dri/renderD128 ] && [ -w /dev/dri/renderD128 ]; } || sudo -n chmod 666 /dev/dri/renderD128 /dev/dri/card0

# A stale wayland-0 socket of an earlier session is replaced by KWin itself.
systemd-run --user --quiet --unit=e2e-kde-kwin "${E[@]}" \
  kwin_wayland --virtual --width 1920 --height 1080 --no-lockscreen --socket $D
for _ in $(seq 100); do [ -S "$XDG_RUNTIME_DIR/$D" ] && break; sleep 0.1; done
for _ in $(seq 50); do busctl --user status org.kde.KWin >/dev/null 2>&1 && break; sleep 0.1; done
# KWin shows the pointer only while a pointer device exists.
systemd-run --user --quiet --unit=e2e-kcursor "${E[@]}" python3 "$BIN_DIR/kcursor.py"
kbuildsycoca6 >/dev/null 2>&1 || true
systemd-run --user --quiet --unit=e2e-kde-kded "${E[@]}" kded6
systemd-run --user --quiet --unit=e2e-kde-plasmashell "${E[@]}" plasmashell --no-respawn
systemd-run --user --quiet --unit=e2e-kde-portal "${E[@]}" "/usr/lib/$(uname -m)-linux-gnu/libexec/xdg-desktop-portal-kde"
sleep 1
systemctl --user start xdg-desktop-portal
for _ in $(seq 100); do busctl --user status org.kde.plasmashell >/dev/null 2>&1 && break; sleep 0.1; done
sleep 4
