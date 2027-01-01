# End-to-end tests

The cases are listed in [checklist-linux.md](checklist-linux.md) and
[checklist-macos.md](checklist-macos.md). `linux/` and `macos/` hold fixed scripts for them:
one command runs cases in a test VM and prints one line per case. They run on request, not in CI.
[Output](#output) and the rule that nothing unchecked is a `pass` are the same for both.

The levels, in the checklists' first lines:

- S: smoke. Run in every release test, scripted: every S case has a script. A case that found a
  real bug in a release or PR test stays S, even if another case looks like it.
- F: full. Run when the section is affected. An F case without a script is printed as
  `not scripted`, with a reason or `not yet`.
- M: manual. The case cannot run in the VMs: a second screen, a microphone, a logout, scaling, a
  clean install or update, a real Mac (memory). Nobody runs it unless the code it covers changed;
  then the owner does it by hand. A release report lists M cases as "manual", not as "not
  tested". They have no script and print `not scripted` with the reason.
- K, after the level on Linux (`S K`): the case also runs on KDE. `run.sh kde K` is the KDE list;
  GNOME runs every S case.

## What has run

- Linux, GNOME: all S cases. Linux, KDE: the K cases (the ones that behave differently there).
- macOS: all S cases, and the F cases of CAP, REC, EDIT and FILE when their section is affected.

## Order, gate, retry

- CAP-01, REC-02, EDIT-01 and FILE-01 run first, whatever the order of the selection, when they are
  in it. If one fails (also after its retry) the run stops with `ABORT basics broke`. Everything
  else runs in checklist order.
- After 4 failed cases in a row the run stops with `ABORT 4 cases failed in a row`.
- A case that fails is run once more from a fresh start. If that passes, the result is
  `passed-on-second-try` with the first reason, never a plain `pass`: the report names these
  cases, because they are either a flaky script or an intermittent app fault. The pictures of the
  first try are kept as `<ID>-<system>-try1-<n>.png`. A second failure is a `fail` with both reasons.

# Linux

## Prerequisites

- On the host: [Lima](https://lima-vm.io), Python 3, ffmpeg (for the overview sheets).
- A running Ubuntu VM (default name `lightsnap`) used only for tests. The scripts change its
  desktop settings and start GNOME Shell with `--unsafe-mode` and KWin without permission checks.
- In the VM: GNOME Shell with the AppIndicator extension, KDE Plasma 6 (`kwin-wayland`,
  `plasma-workspace`, `xdg-desktop-portal-kde`), `python3-gi`, `python3-pil`, `gir1.2-gtk-4.0`,
  `ffmpeg`, `xclip`, `wl-clipboard`, `gcc`, `libwayland-dev`, `libei-dev`,
  `plasma-wayland-protocols`, and `sudo` without password (KDE loads the `vgem` module).
- The build under test, built or installed in the VM.
- A screen of 1920 x 1080. The scripts start their own headless session with one such virtual
  monitor; a session of another size stops the run with `ABORT the screen is not 1920x1080`.
- Screen sharing and shortcut dialogs of the portals confirmed once per desktop. A run aborts
  with a `preflight` picture if the screen capture does not work.

## Usage

    limactl start --tty=false lightsnap
    DYOSNAP_BIN='~/target/release/dyosnap' e2e/linux/run.sh gnome CAP REC-02
    DYOSNAP_BIN='~/target/release/dyosnap' e2e/linux/run.sh kde K
    limactl stop lightsnap

Selectors are case IDs (`CAP-01`), sections (`CAP`), levels (`S`, `F`, `M`) or `K` (KDE), read
from the checklist. Variables: `DYOSNAP_BIN` (required, path in the VM), `DYOSNAP_VM` (`lightsnap`),
`E2E_OUT` (`e2e/out`, ignored by git), `E2E_CHECKLIST` (`e2e/checklist-linux.md`).

The run uses the VM user's own DyoSnap folders. Settings, screenshots, videos and the autostart
file are saved before and put back after, also after an aborted run (at the next start). The same
goes for the desktop settings that cases change (DyoSnap's shortcuts, light or dark look, GNOME
extensions, notification banners), kept in `~/dyosnap-e2e/desktop-<desktop>.json` in the VM.
A full run of both desktops takes several hours; run sections one at a time.

## Output

    CAP-01 pass  frozen (pixels changed in 1 s) 0; ...
    CAP-02 look  dimmed brightness 217 -> 113; EYES: crosshair, round loupe, ...
    CAP-09 fail  clipboard image 501x241 (want marker) [CAP-09-gnome-2.png]
    CAP-22 not scripted  needs 200 % scaling

- `pass`: everything in the case's Expected was checked by the shell.
- `look`: the shell checks passed, the part after `EYES:` needs somebody to look. The
  pictures of these cases are combined into overview sheets (4 per sheet), whose paths are
  printed after the lines.
- `fail`: a check, a step or a timeout failed, the app exited or wrote `crash.log`.
- `passed-on-second-try`: failed once, passed when run again (see Order, gate, retry).
- Screenshots are `<ID>-<gnome|kde>-<n>.png`; details are in `run-<desktop>.log`.
- Exit code 0 without failures, 1 with a failed case, other if the run itself broke.

## What differs from doing it by hand

- Settings are written to `settings.json` before the app starts, not clicked in Settings
  (capture cursor, delay, after-capture mode, autosave, quality and so on).
- "Another app" for the clipboard is `xclip` or `wl-copy`/`wl-paste`.
- Every toast the app shows is also written to its log (`toast: <text>`), and a case checks
  the text there (`c.check_toast("Could not save")`): a toast is on screen for 4 s only, a picture
  is taken too late more often than not. The pictures of these cases are kept.
- Tray entries are chosen over D-Bus (`com.canonical.dbusmenu`), not clicked.
- Buttons are clicked at fixed positions relative to DyoSnap's windows (`guest/ui.py`):
  the app has no accessibility tree. A layout change shows as failing cases there.
- Shortcuts are changed in GNOME Settings (clicked) and over kglobalaccel on KDE; writing
  GNOME's setting alone reaches neither the shell nor the app.
- Links and folders that DyoSnap opens go to a stand-in `xdg-open` that records them; without a
  browser or video player in the VM such cases end in `look`.
- "Open With" and file manager starts are done by running `dyosnap <file>`.
- KDE notification popups cannot be read: the check is the D-Bus call plus a popup of
  notification size; the desktop's own "Unread Notification" summary does not count.
- The default folders are those of a system without XDG user folders unless
  `~/.config/user-dirs.dirs` names them.

## Not scripted

The reason is printed with the case; all reasons are in
[linux/guest/not_scripted.py](linux/guest/not_scripted.py). In short: two screens, scaling and
resolution changes, microphones and audio, more than an hour, installing, updating and removing
packages, Fedora and no-ffmpeg installs, logout and suspend, a clean user profile, portal
permission dialogs that stay confirmed, some desktop settings pages, a mouse wheel, the custom
colour picker and single steps that are not automated. An ID without a script or a reason prints
`no script yet`.

## Add a case

1. Add the row to the checklist first; its ID and level come from there.
2. In `linux/guest/cases_<section>.py` (new files are picked up by name) write

       @case("HOME-01")
       def home01(c):
           c.reset()                       # default settings, empty folders, marker on the clipboard
           c.launch(background=False)
           win = c.wait_window("home window")
           c.shot("first start")
           c.eq("width", win["w"], 980)    # a check: shown in the line, a mismatch fails
           c.eyes("heading, four tiles")   # what the shell cannot check: verdict "look"

   `c.open()` is reset + test picture + app. Helpers are in `guest/framework.py` (app, windows,
   clipboard, files, video, recording, notifications, dialogs), `guest/common.py` (Settings,
   home and video windows, folder dialogs, the `xdg-open` stand-in) and `guest/ui.py`
   (positions, `Editor`, `Video`). Use `desktops=("kde",)` for a case of one desktop.
   A case that changes a desktop setting calls `c.keep_desktop()` first; anything else it
   changes outside DyoSnap's folders is undone with `c.cleanup(fn)`.
3. Remove the ID from `not_scripted.py` if it is there.
4. Run it on GNOME and KDE and look at its pictures once. Never let a case print `pass`
   for something it did not check. A click or key that must show an effect and that the VM
   may lose goes through `c.act_until(do, done)`: it repeats the input until the effect shows.

# macOS

## Prerequisites

- On the host: [Lima](https://lima-vm.io), Python 3, ffmpeg (decodes screenshots, makes the test
  files and the overview sheets). No other Python packages.
- A running macOS 27 VM (default name `dyosnap-macos`) used only for tests, auto login on, screen
  lock off (System Settings > Lock Screen: never require the password, never turn the display
  off). A run stops if the screen is locked.
- A screen of 1920 x 1200 points (3840 x 2400 pixels). The scripts do not change it: if the VM
  starts with another size, for example that of its window, set it first, else the run stops with
  `ABORT the guest screen is not 1920x1200 points`.
- In the VM, confirmed by hand once: the SSH shell (`sshd-keygen-wrapper`) under "Device Control
  and Data Access" and "Screen & System Audio Recording", and DyoSnap under "Screen & System
  Audio Recording" (window capture also asks once for the system's window picker). Nothing else
  is installed there: no Homebrew, Python or developer tools.
- A build on the host (`scripts/bundle.sh`) signed with the same certificate as the one that got
  the permission, else macOS asks again and the run stops at `preflight`.

## Usage

    limactl start --tty=false dyosnap-macos
    e2e/macos/run.sh CAP REC-02
    e2e/macos/run.sh S
    limactl stop dyosnap-macos

Selectors are as for Linux (`K` is Linux only). Variables: `DYOSNAP_VM` (`dyosnap-macos`), `DYOSNAP_APP`
(the `DyoSnap.app` under test on the host, default `dist/DyoSnap.app`; it is copied to
`/Applications` in the VM), `E2E_OUT` (`e2e/out`), `E2E_CHECKLIST` (`e2e/checklist-macos.md`).

The run uses the VM user's own DyoSnap folders. `~/Library/Application Support/DyoSnap`,
`~/Pictures/DyoSnap` and the videos in `~/Movies` are copied to `~/dyosnap-e2e/backup` before
the first case and put back after the last one, also after an aborted run (at the next start).
The installed app is not put back. A case takes 20 seconds to a few minutes: the VM renders in
software.

Screenshots are `<ID>-macos.png` (`-1`, `-2` ... when a case has several), details are in
`run-macos.log`.

## What differs from doing it by hand

- The scripts run on the host and drive the VM over SSH: input with `CGEvent`
  (`macos/guest/input.js`), windows and clipboard with `macos/guest/probe.js`.
- Settings are written to `settings.json`, not clicked in Settings, except where Settings is what
  a case tests. A case starts without welcome and start window (`show_start_window` false) unless
  it needs the start window.
- A known picture covers the desktop (`macos/guest/backdrop.js`).
- Buttons are clicked at fixed positions relative to DyoSnap's windows (`macos/ui.py`): the app
  has no accessibility tree. A layout change shows as failing cases there.
- The VM sometimes loses input on the overlays. A first drag on the capture overlay is repeated
  once, clicks on Record and drags on the record overlay up to six times; each repeat is noted in
  the log. Lost input can still fail a REC case (seen with REC-04, REC-07 and REC-08): repeat it
  and read the log before you take it for an app fault.
- "Another app" is TextEdit, or the guest's pasteboard is read directly. Instead of Preview's
  New from Clipboard the clipboard is read.
- "Open With", files opened from Finder and dropped files are `open -a DyoSnap <file>`; a second
  start from Finder is `open`.
- "No window at start" is checked by polling the window list in the guest (`macos/guest/watch.js`).
- Every toast the app shows is also written to its log (`toast: <text>`), and a case checks the
  text there (`c.check_toast("Could not save")`), see Linux.
- Notification banners cannot be read: cases with a notification end in `look`, and a banner
  only shows if the VM allows DyoSnap's notifications.

## Not scripted

The reason is printed with the case; the reasons are in
[macos/not_scripted.py](macos/not_scripted.py), some in the section's `macos/cases_*.py`. In short:
two screens, microphones and audio, more than an hour, a virtual display of an odd width, a test
copy without ffmpeg, a fresh download, installing and updating from release zips, permissions
switched off, a logout, switching the display mode, click marks in a video, drag and drop from
Finder, the custom colour picker, the crop buttons. F cases are scripted in CAP, REC, EDIT and
FILE only; most others say `not yet`. An ID without a script or a reason prints `no script yet`.

## Add a case

As for Linux, in `macos/cases_<section>.py` (new files are picked up by name):

    @case("HOME-01")
    def home01(c):
        c.open({"show_start_window": True})   # reset, settings, app
        win = c.wait_window("start window")
        c.shot("first start")
        c.eq("width", win["w"], 980)
        c.eyes("heading, four tiles")

A click or key that the VM may lose and that must show an effect: `c.act_until(do, done)` repeats
it (up to 3 times) until `done()` holds; `c.check_toast(text)` checks a toast in the app log.
Helpers are in `macos/framework.py` (app, windows, input, clipboard, files, video, recording),
`macos/common.py` (menu bar menu, file dialogs, test files, start window, Settings),
`macos/ui.py` (positions, `Editor`, `Video`) and `macos/images.py` (picture checks). Screenshots are in points, files and
the clipboard in pixels. Anything changed outside DyoSnap's folders is undone with
`c.cleanup(fn)`. Delete files in the VM only below `${HOME:?}` or `${G:?}`.
