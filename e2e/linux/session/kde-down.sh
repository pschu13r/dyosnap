#!/bin/bash
# Stops the KDE session of kde-up.sh.
for u in dyosnap e2e-kcursor e2e-kde-portal e2e-kde-plasmashell e2e-kde-kded e2e-kde-kwin \
  kde-cursor kde-portal kde-plasmashell kde-kded kde-kwin xdg-desktop-portal plasma-kactivitymanagerd; do
  systemctl --user stop "$u" 2>/dev/null
  systemctl --user reset-failed "$u" 2>/dev/null
done
# Helpers that D-Bus started inside the KDE session: only those that did not run before
# kde-up.sh, by process id. Without its list nothing is killed.
before="$XDG_RUNTIME_DIR/e2e-kde.before"
if [ -f "$before" ]; then
  for pid in $(pgrep -u "$(id -u)" -f 'kactivitymanagerd|kiod6|kwalletd6|kglobalacceld|DiscoverNotifier|xdg-desktop-portal-kde|polkit-kde'); do
    grep -qx "$pid" "$before" || kill "$pid" 2>/dev/null
  done
  rm -f "$before"
fi
systemctl --user unset-environment KDE_FULL_SESSION KDE_SESSION_VERSION QT_QPA_PLATFORM XDG_MENU_PREFIX \
  KWIN_WAYLAND_NO_PERMISSION_CHECKS KWIN_SCREENSHOT_NO_PERMISSION_CHECKS
true
