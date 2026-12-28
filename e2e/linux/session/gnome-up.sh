#!/bin/bash
# Starts a headless GNOME Wayland session with one virtual 1920x1080 monitor.
# For the test VM only: it changes GNOME settings and runs the shell with --unsafe-mode
# (the scripts need it for screenshots and the window list).
set -e
export XDG_CURRENT_DESKTOP=ubuntu:GNOME XDG_SESSION_TYPE=wayland XDG_SESSION_DESKTOP=ubuntu
systemctl --user import-environment XDG_CURRENT_DESKTOP XDG_SESSION_TYPE XDG_SESSION_DESKTOP
dbus-update-activation-environment --systemd XDG_CURRENT_DESKTOP XDG_SESSION_TYPE XDG_SESSION_DESKTOP
systemctl --user start pipewire pipewire-pulse wireplumber
gsettings set org.gnome.shell enabled-extensions "['ubuntu-appindicators@ubuntu.com']"
gsettings set org.gnome.desktop.session idle-delay 0
gsettings set org.gnome.desktop.screensaver lock-enabled false
systemctl --user stop gnome-headless 2>/dev/null || true
systemctl --user reset-failed gnome-headless 2>/dev/null || true
systemd-run --user --quiet --unit=gnome-headless -E XDG_CURRENT_DESKTOP -E XDG_SESSION_TYPE -E XDG_SESSION_DESKTOP \
  gnome-shell --headless --unsafe-mode --virtual-monitor 1920x1080
for _ in $(seq 50); do [ -S "$XDG_RUNTIME_DIR/wayland-0" ] && break; sleep 0.2; done
systemctl --user set-environment WAYLAND_DISPLAY=wayland-0
dbus-update-activation-environment --systemd WAYLAND_DISPLAY=wayland-0
# graphical-session.target is not active without gnome-session, so start the portal by hand.
systemctl --user stop xdg-desktop-portal xdg-portal-gnome-manual 2>/dev/null || true
systemctl --user reset-failed xdg-portal-gnome-manual 2>/dev/null || true
systemd-run --user --quiet --unit=xdg-portal-gnome-manual -E WAYLAND_DISPLAY=wayland-0 -E XDG_CURRENT_DESKTOP \
  /usr/libexec/xdg-desktop-portal-gnome
sleep 1
systemctl --user start xdg-desktop-portal
sleep 2
