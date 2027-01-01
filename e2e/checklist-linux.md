# E2E checklist: Linux (GNOME and KDE Plasma)

Based on main 30873d6 (2026-12-26). The same function has the same ID in both lists. A new case takes the next free number; numbers are never reused.
Level S: smoke, run in every release test. Level F: full, run when the section is affected.
A case applies to GNOME and KDE unless Needs names one.

## Preparation

1. Fresh settings means: quit DyoSnap and delete ~/.config/DyoSnap/settings.json.
2. Open the home window: it shows at every start unless "Show this window at every start" is off (settings.json: show_start_window). While DyoSnap runs, run dyosnap again.
3. Install wl-clipboard for wl-paste. ffmpeg and ffprobe come with the system.
4. Make test files in ~/DyoTest: test.png 800 x 600 with text, a JPG, big and tall pictures, small.png 200 x 120, and clip.mp4: ffmpeg -f lavfi -i testsrc=size=1280x720:rate=30 -f lavfi -i sine -t 10 -pix_fmt yuv420p ~/DyoTest/clip.mp4
5. Set settings back to default after a case that changed them.
6. On GNOME a tray icon needs the AppIndicator extension. Video and picture folders may have translated names.

## INS Install, update, uninstall and start

Source: scripts/bundle-linux.sh, scripts/update-repo.sh, Cargo.toml (package.metadata), linux/, src/main.rs, src/platform/linux/instance.rs, src/platform/linux/system.rs, vendor/eframe/

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| INS-03 | S | Ubuntu or Debian: run the three apt commands from the README (keyring to /usr/share/keyrings, dyosnap.sources to /etc/apt/sources.list.d, sudo apt update && sudo apt install dyosnap). | Install succeeds without a signature warning. ffmpeg is installed as a dependency. dyosnap --version prints DyoSnap <version>. | Ubuntu or Debian, clean VM |
| INS-04 | S | Fedora: sudo dnf config-manager addrepo --from-repofile=https://dyosnap.github.io/dyosnap.repo, then sudo dnf install dyosnap. Accept the key. | Install succeeds and the signature check passes. An ffmpeg is installed. On GNOME the package gnome-shell-extension-appindicator is installed too. On KDE it is not pulled in for DyoSnap. | Fedora, clean VM |
| INS-05 | F | Without the repository: download dyosnap_<version>-1_<arch>.deb from Releases and run sudo apt install ./dyosnap_<version>-1_<arch>.deb. | Install succeeds, ffmpeg comes with it. /etc/apt/sources.list.d/dyosnap.sources and /usr/share/keyrings/dyosnap-archive-keyring.asc exist. sudo apt update lists dyosnap.github.io without errors. | Ubuntu or Debian |
| INS-06 | F | Without the repository: download dyosnap-<version>-1.<arch>.rpm and run sudo dnf install ./dyosnap-<version>-1.<arch>.rpm. | Install succeeds. /etc/yum.repos.d/dyosnap.repo and /etc/pki/rpm-gpg/RPM-GPG-KEY-dyosnap exist. sudo dnf makecache works. | Fedora |
| INS-07 | F | Install ffmpeg. Unpack DyoSnap-<version>-linux-<arch>.tar.gz into a folder whose name has a space. Start ./dyosnap from a terminal. | The app starts. ~/.local/share/applications/io.github.pschu13r.DyoSnap.desktop exists with an Exec line that quotes the path. The icon is at ~/.local/share/icons/hicolor/256x256/apps/io.github.pschu13r.DyoSnap.png. The app list shows DyoSnap. | no DyoSnap package installed |
| INS-08 | F | After INS-07 quit DyoSnap. Install the .deb or .rpm. Start dyosnap once from a terminal. | The tarball entry and icon under ~/.local/share are gone. The app list shows DyoSnap once and it starts /usr/bin/dyosnap. If Launch at login was on, ~/.config/autostart/io.github.pschu13r.DyoSnap.desktop now points to /usr/bin/dyosnap. | tarball installed first |
| INS-09 | F | Open the app list (GNOME Activities, KDE application launcher) and search DyoSnap. Start it from there. | One entry with the camera icon and name DyoSnap. It starts the app. |  |
| INS-10 | F | In Files or Dolphin right click a PNG, choose Open With DyoSnap. Do it once with DyoSnap closed and once running. | The picture opens in the editor both times. There is still only one dyosnap process. |  |
| INS-11 | F | Run dyosnap --version and dyosnap -V. | Both print DyoSnap <version> (the version shown under Settings > About) and exit at once, also while DyoSnap runs. No tray icon or window appears. |  |
| INS-12 | S | Fresh settings. Start DyoSnap, quit from the tray, start it again. Then turn off "Show this window at every start", quit and start again while watching the window list. | The first two starts show the start window with the box ticked. With the box off the start shows only the tray icon: no window, not even for a moment. |  |
| INS-13 | S | With DyoSnap running, run dyosnap in a terminal. | The command returns at once. The running DyoSnap shows its window in front. pgrep -x dyosnap gives one line and there is one tray icon. |  |
| INS-14 | F | With DyoSnap running, run dyosnap --background. Then run dyosnap <path to a PNG>. | The first command opens nothing and returns. The second opens the PNG in the running app. One process only. |  |
| INS-15 | S | With an older version from the repository: change one setting and quit. Run sudo apt update && sudo apt install --only-upgrade dyosnap (Fedora: sudo dnf upgrade dyosnap). | The new version is installed (dyosnap --version). Settings are kept. No new screen share question for the same screens. | older release installed from the repository |
| INS-16 | F | Quit DyoSnap. Run sudo apt remove dyosnap (Fedora: sudo dnf remove dyosnap). Turn Launch at login off before, then repeat once with it on and log out and in. | /usr/bin/dyosnap and the app list entry are gone. No DyoSnap starts after login and no error dialog appears. ~/Pictures/DyoSnap and ~/.config/DyoSnap stay. | logout |
| INS-17 | F | Ubuntu: delete /etc/apt/sources.list.d/dyosnap.sources and run sudo apt update. Fedora: sudo dnf config-manager setopt dyosnap.enabled=0. | DyoSnap stays installed and runs. The package manager no longer reads dyosnap.github.io. |  |
| INS-18 | F | With the repository added, search DyoSnap in GNOME Software or KDE Discover. | DyoSnap is found, with icon, summary and the Graphics category. | repository added, store metadata refreshed |
| INS-19 | F | Run gh attestation verify <downloaded file> --repo pschu13r/dyosnap for each Linux download. Run ls /usr/share/doc/dyosnap. | Verification succeeds (releases after 2.0.0). THIRD_PARTY_NOTICES.txt is present. | gh signed in, release after 2.0.0 |
| INS-20 | S | Turn "Show this window at every start" off, quit, start. Without any window open: press Super+Shift+C and drag (quit and start again), press Super+Shift+V and record 5 s (start again), choose Settings… and Open… from the tray. | Each works although no window was ever open: the editor opens with the area, the video window opens with the recording, Settings opens alone, the file dialog appears alone and the picture opens in the editor. |  |
| INS-21 | S | With the box off and DyoSnap not running, open a PNG with DyoSnap from Files or Dolphin. Quit. Repeat with an MP4. | The editor or video window opens with the file. No start window shows. |  |

## PER Permissions and portals

Source: src/platform/linux/recording.rs, src/platform/linux/capture.rs, src/platform/linux/portal.rs, src/platform/linux/tray.rs (Hotkeys), src/app/window.rs (permission_prompt)

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| PER-07 | S | Fresh profile. Press Super+Shift+C. In the screen sharing dialog choose all screens (KDE: the screen tiles or Share full Workspace) and keep Remember this selection. Capture an area. Capture again. Quit, start, capture. | The dialog appears only the first time. ~/.config/DyoSnap/screencast-shares has one line. Captures work each time. | no saved share |
| PER-08 | S | Delete ~/.config/DyoSnap/screencast-shares. Press Super+Shift+C and cancel the sharing dialog. Repeat with Super+Shift+V. | No crash. The DyoSnap window opens with the toast Could not read the screen. Allow DyoSnap to take screenshots when your desktop asks. The next try shows the dialog again. | no saved share |
| PER-09 | F | Capture once with one screen. Add a second screen and capture. Remove it again and capture. | The new layout asks once. The old layout asks nothing. screencast-shares has one line per layout. | 2 screens |
| PER-10 | S | Fresh profile, first start. If the window shows the note Allow screenshots, click Allow… and confirm the system question. | GNOME: the note explains that full screen and timed captures and recordings need permission once. After Allow… a toast says Screenshots allowed and the note is gone. It does not come back after restart. KDE: record whether the note appears. If it does, the same applies. | fresh profile |
| PER-11 | F | Fresh profile. On the Allow screenshots note click Later. | The note closes. Captures by Super+Shift+F still run (the desktop may ask then). | fresh profile |
| PER-12 | S | First start. In the global shortcuts dialog of the desktop confirm the suggested keys. | The dialog lists the DyoSnap actions, among them Capture area, Capture previous area, Capture fullscreen, Fullscreen after delay, Capture window, Open Latest Image, Record video, Open from Clipboard, Record/Pause and Stop. Settings > Screenshots shows Super+Shift keys. It does not ask again after restart. | fresh profile, GNOME 48 or later, KDE Plasma 6 |
| PER-13 | F | Fresh profile. Cancel the global shortcuts dialog. Use the tray menu to capture. | No crash. Shortcuts do nothing. The tray capture works. The log ~/.local/state/dyosnap/dyosnap.log names global shortcuts. | fresh profile |
| PER-14 | F | Open Settings > Screenshots. Click Change Shortcuts…. Change one key in the desktop page. | The page says Your desktop manages global shortcuts. The desktop page for DyoSnap opens. The new key is shown in Settings and in the tray menu and it works. If the button is missing, the portal is older than version 2: change the key in GNOME Settings > Apps > DyoSnap or KDE System Settings > Keyboard > Shortcuts. |  |

## TRAY Menu bar and tray icon

Source: src/platform/linux/tray.rs, src/platform/linux/gnome_ext.rs, src/app/linux.rs, src/app/home_view.rs (tray_card), src/app/events.rs (build_menu)

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| TRAY-01 | S | Start DyoSnap and open the tray menu. On KDE check a light and a dark panel. | A camera icon that stays readable, in the shape and size of the macOS menu bar camera (the camera of the app icon: rounded body, rounded bump on top, one large round hole as the lens). Entries in order: Capture Area, Capture Previous Area, Capture Fullscreen, Record Video, line, Open…, Open from Clipboard, Open Latest Image, line, Latest Snaps, Saved Snaps Folder, line, Settings…, Quit. If the panel draws keys, they are the ones the desktop has (such as Super+Shift+C), and an action without a key shows none. | GNOME needs the AppIndicator extension on |
| TRAY-02 | S | Click Capture Area in the tray menu and drag an area. Then Capture Fullscreen. Then Capture Previous Area. | Each gives a picture that opens in the editor in front and is on the clipboard. |  |
| TRAY-03 | S | Click Record Video in the tray menu. | The record area overlay opens. Esc closes it. |  |
| TRAY-04 | F | With no DyoSnap window open, click Open… in the tray menu and pick a PNG. | The file dialog appears alone. The picture opens in the editor. |  |
| TRAY-05 | F | Copy a picture in another app. Click Open from Clipboard. Then copy plain text and click it again. | First: the picture opens in the editor. Second: toast There is no picture on the clipboard. |  |
| TRAY-06 | F | On a fresh profile click Open Latest Image. Then capture, close the editor and click it again. | Fresh: toast No screenshot taken yet. Later: the last screenshot opens, also if it was never saved. |  |
| TRAY-07 | F | On a fresh profile open Latest Snaps. Then save more than 10 pictures and videos and open it again. Click one entry, also a file name with an underscore. | Fresh: one greyed entry Nothing saved yet. Later: the 10 newest files, newest first, underscores shown correctly. The chosen file opens. |  |
| TRAY-08 | F | Delete ~/Pictures/DyoSnap. Click Saved Snaps Folder. | The folder is made again and opens in the file manager. |  |
| TRAY-09 | S | Click Settings… while no DyoSnap window is open. | Only the settings window opens (its title starts with DyoSnap), no start window behind it. Closing it leaves no window. |  |
| TRAY-10 | S | Click Quit. | Icon gone, no dyosnap process (pgrep -x dyosnap is empty), shortcuts no longer react. |  |
| TRAY-11 | S | Start a recording. Look at the tray icon, its tooltip and its menu. Wait 70 s. | Icon is a red dot with a ring that fills once a minute in steps of 5 s. The tooltip reads DyoSnap mm:ss (GNOME draws no tooltip: read it over D-Bus). The menu has only Finish Recording, Pause / Resume and Cancel Recording. |  |
| TRAY-12 | S | While recording choose Pause / Resume, wait 5 s, choose it again, then Finish Recording. | While paused the icon and ring are orange and the time stands still. After the second click red again. Finish opens the video window and the camera icon is back. |  |
| TRAY-13 | F | Start a recording and choose Cancel Recording. | Recording ends, no video window, no file, camera icon and full menu are back. |  |
| TRAY-14 | S | Turn the AppIndicator extension off (it is installed). Start DyoSnap. On the card No tray icon click Turn on. | The window opens with the card No tray icon that says the extension is installed. Shortcuts work. After Turn on the tray icon appears without restart and the card goes. | GNOME |
| TRAY-15 | F | Uninstall the extension package. Start DyoSnap. Click Copy on the card. | The card says the extension is not installed and shows sudo apt install gnome-shell-extension-appindicator (Fedora: sudo dnf install gnome-shell-extension-appindicator). A toast says Copied the command and the clipboard holds it. | GNOME |
| TRAY-16 | F | Install the extension while logged in, without a new login. Start DyoSnap. Click Turn on, then Later. Log out and in. | Card offers Turn on, then Log out now and Later. After Later it says the tray icon appears after your next login. After login the icon is there. Other enabled extensions stay enabled (gsettings get org.gnome.shell enabled-extensions). | GNOME, logout |
| TRAY-17 | F | Same as TRAY-16 but click Log out now. | GNOME asks to confirm the logout. After login the tray icon is there. | GNOME, logout |
| TRAY-18 | F | With no tray host: close the DyoSnap window, press Super+Shift+C, then run dyosnap in a terminal. | The window goes away and the app keeps running. The capture works. The second start brings the window back. | GNOME with the extension off |
| TRAY-19 | F | With the tray icon visible turn the extension off and on again. | When off, no window pops up by itself. The next opened window shows the card. When on, the icon returns without restart. | GNOME |
| TRAY-20 | F | With no DyoSnap window click Settings… in the tray menu. With only Settings open click Open Latest Image. Close all windows, open Settings the same way again, choose Open… and pick a video. | The editor opens, later the video window. The app keeps running (same pid) and Settings stays usable. |  |

## KEY Global shortcuts

Source: src/settings.rs (default_hotkey, ExtraDir), src/platform/linux/tray.rs (Hotkeys), src/prefs_view.rs (shortcut_card), src/app/events.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| KEY-01 | S | With another app in front press Super+Shift+C, Esc, Super+Shift+V, Esc. | Super+Shift+C opens the screenshot overlay, Super+Shift+V the record overlay. On KDE they open in front. | shortcuts confirmed |
| KEY-02 | S | Press Super+Shift+F. Press Super+Shift+T and wait. Press Super+Shift+E. | Super+Shift+F takes the screen with the mouse. T takes it after 5 s. E opens the latest picture. |  |
| KEY-03 | F | Capture an area. Press Super+Shift+G. Then press Super+Shift+W. | G takes the same area again without choosing. W starts window capture. |  |
| KEY-04 | S | In the desktop shortcut settings (or Change Shortcuts…) give Open from Clipboard a key. Copy a picture and press it. | Settings show the key, and the tray menu does too without a restart. GNOME draws no tray keys: read the menu over D-Bus (com.canonical.dbusmenu GetLayout, property "shortcut"). The picture opens in the editor. |  |
| KEY-06 | F | In the desktop settings try to give two DyoSnap actions the same key. | The desktop handles the conflict. Each key starts at most one action and DyoSnap shows what the desktop has. |  |
| KEY-07 | F | Fresh profile with a custom desktop shortcut already on Super+Shift+C. Start DyoSnap. | No crash. Other shortcuts work. KDE: right after its dialog, without a restart and without a second dialog, the row shows Not set or the other key the desktop chose, and the tray menu shows the same; the other keys work. GNOME reports the key as bound: the row shows Super+Shift+C and only the desktop's action runs. | fresh profile |
| KEY-08 | F | Remove the key of Capture area in the desktop settings. Press Super+Shift+C. | Settings show Not set and the tray menu shows no key for Capture Area. The key does nothing. |  |
| KEY-10 | S | Settings > Screenshots, More folders > Add folder, choose Work. Confirm the new shortcut in the desktop dialog and give Capture area to Work a key. Press it and drag an area. | Work contains Snap YYYY-MM-DD HH-MM-SS.png. The clipboard holds the picture. A notification Saved with the path appears. No editor opens. GNOME shows the whole shortcut list again with old keys kept, KDE asks only for the new one. |  |
| KEY-13 | F | In a DyoSnap window press Ctrl+,. | Settings opens. |  |

## CAP Screenshots

Source: src/app/capture/mod.rs, src/app/capture/overlay.rs, src/app/capture/select.rs, src/app/capture/look/overlay.rs, src/app/events.rs, src/app/frame.rs, src/app/files.rs, src/platform/linux/recording.rs (capture_all_screens), src/platform/linux/capture.rs, src/platform/linux/windows.rs, src/platform/linux/clipboard.rs, src/platform/linux/wl_clipboard.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| CAP-01 | S | Default settings. Press Super+Shift+C, drag a rectangle, release. | Screen freezes, picture is taken on release. The editor opens. The clipboard holds image/png (KDE: wl-paste -l, GNOME: xclip -selection clipboard -t TARGETS -o). No new file in ~/Pictures/DyoSnap. |  |
| CAP-02 | S | Press Super+Shift+C and move the mouse without pressing. | Screen is dimmed. Crosshair, round loupe, card with pixel position and 6 digit colour. Hint: Drag to choose the area, Enter: whole screen, Esc: cancel. No mouse pointer is baked into the frozen picture. |  |
| CAP-03 | S | Show a solid colour patch of a known value. Press Super+Shift+C, drag, note size and colour, release. Save and check the pixel size with file. | The card shows width × height in pixels. The saved picture has exactly this size. The colour matches the patch. Also correct at 200 % scaling. |  |
| CAP-04 | F | Press Super+Shift+C and drag to the bottom right corner of the screen. Also click once and drag 1 or 2 pixels. | The picture reaches the last pixel at 100 % and 200 %. A click does nothing. An area under 3 pixels is dropped and the overlay stays. |  |
| CAP-05 | S | Press Super+Shift+C, start a drag, press Esc. Then again at once. | Overlay closes, no window opens, clipboard unchanged, no file. The screen sharing indicator of the desktop goes away. |  |
| CAP-06 | F | Press Super+Shift+C, then Enter without dragging. | The whole screen with the mouse is captured. |  |
| CAP-07 | F | Press Super+Shift+C twice. Then Super+Shift+C followed by Super+Shift+V. | Same key cancels. The other key replaces the screenshot overlay with the record overlay. |  |
| CAP-08 | S | Press Super+Shift+W. KDE: hover a window and click. GNOME: pick a window in the GNOME picker and confirm. | KDE: hint Click a window, Drag for an area, Esc: cancel. The hovered window is highlighted, the click takes it with title bar (windows on top of it are included). GNOME: the desktop picker takes the shot. On both the editor opens and the clipboard holds the picture. |  |
| CAP-09 | F | Press Super+Shift+W and press Esc (GNOME: close the picker). | Nothing is captured, no window opens, no error. |  |
| CAP-10 | F | On KDE press Super+Shift+W and drag instead of clicking. | The dragged area is captured. | KDE |
| CAP-11 | S | Press Super+Shift+F. Then turn Capture mouse cursor off (Recording options) and repeat. | The whole screen with the mouse, not dimmed, without DyoSnap in it. Pointer in the picture only while Capture mouse cursor is on. Pixel size equals the screen resolution. |  |
| CAP-12 | S | Settings > Screenshots, set Timed capture after to 3 s. Press Super+Shift+T and open a menu in another app. | After about 3 s the screen is captured. Record whether the menu is still in the picture. |  |
| CAP-13 | F | Set the delay to 10 s. Press Super+Shift+T, wait 2 s, press it again. | Cancelled. No picture after 10 s. |  |
| CAP-14 | F | Open the window (run dyosnap). Click Timed Capture (5 s), then the tiles Capture Area, Capture Full Screen and Capture Window. | The label shows the set delay. The window closes before each capture and is not in the picture. |  |
| CAP-15 | S | Restart DyoSnap. Press Super+Shift+G, drag an area. Change the content, press Super+Shift+G again. | First call opens the overlay. Second takes the same area without choosing. |  |
| CAP-16 | F | Capture an area, then Super+Shift+F, then Super+Shift+G. | G repeats the chosen area, not the full screen. |  |
| CAP-17 | S | Set After screenshot to Save to folder and copy. Capture an area. | File ~/Pictures/DyoSnap/Snap YYYY-MM-DD HH-MM-SS.png exists. Clipboard holds image/png. Notification Saved with the path. No window opens. |  |
| CAP-18 | S | Set After screenshot to Copy to clipboard only. Capture and paste into another app. | The picture pastes. No window, no new file. Open Latest Image shows the picture. Also on GNOME. |  |
| CAP-19 | F | Open DyoSnap editor mode, turn Autosave screenshots on. Capture. | Editor opens and the file is already in ~/Pictures/DyoSnap. |  |
| CAP-20 | F | Save to folder mode. Set Image file format JPEG and JPEG quality 10, capture. Then 100. | Files end in .jpg (file shows JPEG). Quality 10 is clearly smaller. Clipboard holds image/png. |  |
| CAP-21 | F | Settings > General, Filename template: %T a/b:c %y. Then set it to Fixed and capture twice. | Name starts with Screenshot, slash and colon become dashes. Second file is Fixed (2).png, first unchanged. |  |
| CAP-22 | F | Turn Shrink Retina snaps on. Capture the full screen at 200 % scaling. | Pixel size is half of the native resolution. | 200 % scaling |
| CAP-24 | F | Save to folder mode, Copy the path on. Capture, list clipboard types. Then Copy the image off and capture. | First: the picture wins, image/png only. Second: the file path as text. |  |
| CAP-25 | F | Settings > General, Sound effects on. Capture an area and full screen. Then off. | Shutter sound while on, silent while off. | audio output |
| CAP-26 | S | Open editor and Settings. Press Super+Shift+C and capture. Repeat in Copy to clipboard only mode. | All DyoSnap windows close and are not in the picture. Afterwards only the editor opens or nothing. |  |
| CAP-27 | F | Remove ~/Pictures/DyoSnap. Save to folder mode, capture. | The folder is made again and holds the file. |  |
| CAP-28 | F | Save to folder mode. chmod 500 ~/Pictures/DyoSnap. Capture. Restore with chmod 700. | No crash. No file and no notification. Clipboard still holds the picture. Note whether any error is visible. |  |
| CAP-29 | F | Add an extra folder. Delete it on disk and use its key. Then replace it by a plain file of the same name and use it again. | First: folder is made again. Second: no file, no crash, clipboard holds the picture. Note whether an error is visible. |  |
| CAP-30 | S | With two screens press Super+Shift+C. Move between screens, capture on the second. Then press Super+Shift+F with the mouse on screen 2. | Both screens freeze, only the one with the mouse is grey, grey follows. A frame cannot cross screens. Pictures come from screen 2. | 2 screens |
| CAP-32 | F | Put a full screen app in front, press Super+Shift+C and capture, including the panel. | The overlay is above the app and panels and they are in the picture. |  |
| CAP-33 | F | Start a recording. Press Super+Shift+C, Super+Shift+F, Super+Shift+T. | Nothing happens, the recording goes on. |  |

## REC Screen recording

Source: src/app/capture/overlay.rs, src/app/capture/look/, src/app/capture/rec_session.rs, src/recbar.rs, src/record.rs, src/platform/linux/recording.rs, src/platform/linux/rec_frame.rs, src/app/frame.rs, src/app/events.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| REC-01 | S | With Capture mouse cursor on, put the mouse on a plain spot, press Super+Shift+V and move the mouse away. | Screen freezes with a 75 % frame on the screen with the mouse, 8 handles, size pill, full screen button, panel with Record and summary 15 fps · High · No audio. Hint: Drag to move or resize, Enter: record, Esc: cancel. No mouse pointer is baked into the frozen picture at the old spot. | saved screen share |
| REC-02 | S | In Settings > Video turn Autosave movies on. Press Super+Shift+V, click Record, move windows for 10 s, stop with Super+Shift+V. | KDE: starts at once. GNOME: after the countdown. The video window opens. ~/Videos/Snap YYYY-MM-DD HH-MM-SS.mp4 exists. ffprobe shows h264, 15 fps, no audio, size equal to the size pill. |  |
| REC-03 | F | Autosave movies off. Record and stop. | The video window opens. No new file in ~/Videos until Save. |  |
| REC-04 | S | Press Super+Shift+V. Move, resize and redraw the frame. Record. | Frame follows and stays on its screen. The size pill updates. The video shows exactly the area without overlay. |  |
| REC-05 | F | Draw a frame smaller than 16 points. Then press Enter. | The frame is dropped, hint Drag to choose the area to record. Enter takes the whole screen. |  |
| REC-06 | F | Draw a small area, short ones (360 x 125 and 360 x 70 points), a tiny one (24 x 24), ones near the bottom edge and a narrow one over almost the whole height. | The panel is in the area or below, above or beside it, handles stay usable, it stays on screen. The size pill and the full screen button are on screen and lie over no handle, the panel or the hint. The hint is at the bottom; where it would cover the frame or a handle there, it is at the top. All 8 handles show. |  |
| REC-07 | S | Press Super+Shift+V, click the full screen button, toggle back and again, record 10 s. | Video size is the screen resolution. KDE: no frame, bar at bottom right collapses to a small pill after 3 s. GNOME: countdown first, then only the tray icon. |  |
| REC-08 | S | Press Super+Shift+V and Esc. Again, open Recording options and a menu, press Esc twice. | Esc cancels with no window. With a menu open the first Esc closes only the menu. |  |
| REC-09 | F | Open Recording options. Record once with 10 and once with 60 frames per second. Restart and open the panel. | ffprobe shows 10 and 60 fps. The choice is remembered. |  |
| REC-10 | F | Record the same moving area (wider than 640 px) with High, Medium and Low (half size). | High largest, Medium smaller, Low half width and height. |  |
| REC-11 | S | Audio input: choose a microphone. Record speech 10 s. Then Do Not Record Audio and record. | First video has an aac stream with your voice. Second has no audio stream. No monitor (speaker loopback) source is in the list. | microphone |
| REC-12 | F | Select an external microphone, unplug it, record. | Recording works without sound. No error. The setting still names the device. | removable microphone |
| REC-13 | F | Record with Capture mouse cursor on. Turn it off, record again, then a third time. | Pointer is in the video when on and not when off, from the first recording after the change. With it on and a saved screen share, DyoSnap shares the screen again at Record: the recording starts after a short moment and no second share dialog appears. The switch keeps its value after a restart. | saved screen share |
| REC-15 | F | Open Recording options. | There is no Capture mouse clicks switch. |  |
| REC-16 | S | Record a small area in the middle of the screen. Look at the screen, then at the video. | KDE: red frame outside the area and a light bar below with red dot, time, collapse button, Stop, pause icon and Cancel. GNOME: no frame and no bar. Nothing of DyoSnap is in the video. |  |
| REC-17 | F | On GNOME press Super+Shift+V and Record. Watch. Repeat and press Esc during the countdown. | Red frame and countdown 3, 2, 1 with Recording starts and Esc: cancel, then recording. The countdown is not in the video. Esc cancels, no file. | GNOME |
| REC-18 | S | While recording pause from the tray (KDE: also the bar), wait 5 s, resume, record, stop. | Paused: orange ring (KDE: orange frame and dot), time stands still. One video without the pause. |  |
| REC-19 | F | In the desktop settings give Record/Pause and Stop a key. Use them while recording. | Pause toggles, Stop ends and opens the video window. |  |
| REC-20 | S | Record and press Super+Shift+V again. | Recording stops and the video window opens. No second recording starts. |  |
| REC-21 | S | Start a recording and click Cancel on the KDE bar (GNOME: Cancel Recording in the tray). Repeat after one pause. | No video window, no file, pgrep ffmpeg empty, no rec-* mp4 in $XDG_RUNTIME_DIR/dyosnap. |  |
| REC-22 | F | Drag the KDE bar by the timer. Click the collapse button, click the small pill, drag the pill. | Bar moves and stays on screen, collapses to dot and time, expands on click. | KDE |
| REC-23 | F | Draw a frame reaching to the bottom of the screen and record. | The bar goes below, else above, else to the bottom of the screen, centred on the frame (then it is part of the video). | KDE |
| REC-24 | F | Record longer than one hour. | Time reads 1:00:00, video is complete. | over 1 hour |
| REC-25 | S | On two screens press Super+Shift+V, draw on screen 2, record. | A new frame replaces the old one. Video shows screen 2 only. | 2 screens |
| REC-26 | F | Keep the editor and Settings open, press Super+Shift+V, record. | Both close and are not in the video, not even in the first frames. After stop only the video window opens. |  |
| REC-27 | F | Set Autosave movies on, chmod 500 ~/Videos, record, stop. Restore. | Toast Could not save the video with the reason. No empty file. |  |
| REC-28 | F | Start recording, then pkill ffmpeg. | Recording ends, camera icon is back, a window shows a message starting with Recording stopped. |  |
| REC-29 | F | Tarball install on a system without ffmpeg. Press Super+Shift+V and Record. | With the options open, panel note: Install ffmpeg for frame rate, quality, pause and trimming. After Record the message Recording needs ffmpeg. Install it with your package manager. No crash, no recording state in the tray. | no ffmpeg |
| REC-30 | F | Fedora with ffmpeg-free only: open Recording options and record. | Note Larger files: this ffmpeg has no x264 (see README). The video is h264 and plays. | Fedora with ffmpeg-free |
| REC-31 | F | Delete ~/.config/DyoSnap/screencast-shares. With Capture mouse cursor on press Super+Shift+V, untick Remember this selection and share. Click Record, then stop. | No second share dialog. The recording starts (GNOME after the countdown) with the pointer in the video. The frozen picture has the pointer where it was when the screen was shared. screencast-shares has no line for this layout. | no saved share |

## SYS System behaviour

Source: src/platform/linux/system.rs, src/platform/linux/portal.rs, src/main.rs, src/settings.rs, src/platform/mod.rs, src/app/events.rs (Action::Quit)

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| SYS-01 | S | Settings > General, turn Launch at login on. Log out and in with "Show this window at every start" on, then again with it off. | ~/.config/autostart/io.github.pschu13r.DyoSnap.desktop exists with --background. After login only the tray icon appears, no window even for a moment, and Super+Shift+C works. | logout |
| SYS-02 | F | Turn Launch at login off. Log out and in. | The autostart file is gone and DyoSnap does not start. | logout |
| SYS-03 | F | Capture in Save to folder mode. Then turn on Do Not Disturb and capture again. | A notification from DyoSnap with Saved and the path. It is not closed at once: the banner stays for its normal time, and on GNOME it remains in the notification list. With Do Not Disturb no banner, the file is still saved. |  |
| SYS-04 | F | Suspend and resume. Use Super+Shift+C, the tray and a recording. | All work without restart. A new screen share question only if the screen layout changed. | VM suspend |
| SYS-05 | F | While DyoSnap runs, change resolution or scale, then capture and record. | The desktop may ask for the screen share once. Overlay and result match the new layout. |  |
| SYS-06 | F | Start a recording, then change the resolution of the recorded screen. Stop. | No crash. A playable video. The picture may stand still after the change. | resolution change |
| SYS-07 | S | Start DyoSnap, do one capture, close all windows, wait 2 minutes. Check top -p $(pgrep -x dyosnap). | CPU about 0 %. Note the memory value and compare with the last release. No ffmpeg child remains. No screen sharing indicator stays on. |  |
| SYS-08 | F | Do 20 captures and 5 recordings, close all windows, check memory and $XDG_RUNTIME_DIR/dyosnap. | No steady memory growth. No pile of temp files or pipes. The folder has mode 700. |  |
| SYS-09 | S | While capturing, recording and editing run sudo ss -tunap and filter for dyosnap and ffmpeg. | No network connections or listening ports. |  |
| SYS-10 | F | Capture once, then read ~/.local/state/dyosnap/dyosnap.log. Look for crash.log there. | The log has time stamped lines. No crash.log. |  |
| SYS-11 | F | Append data to dyosnap.log until it is over 1 MB. Quit and start. | The log starts over and is small. |  |
| SYS-12 | F | Change a setting, quit, open ~/.config/DyoSnap/settings.json. Then write invalid JSON into it and start. Restore. | The change is kept. With invalid JSON the app starts with defaults and no crash. |  |
| SYS-13 | F | Start a recording. Run dyosnap to open the window, open the … menu (More) and click Quit DyoSnap. | DyoSnap quits, the recording is dropped, pgrep ffmpeg is empty, the sharing indicator goes. |  |
| SYS-15 | S | Close the window with its close button or Ctrl+W. Then press Super+Shift+C. | The window goes, the app stays in the tray and captures. |  |
| SYS-16 | F | With DyoSnap running switch the desktop between light and dark. Capture and open the window. | Windows follow (Appearance set to System). Capture overlay stays usable. Shortcuts keep working. |  |
| SYS-17 | F | Open the start window and press Ctrl+Q. | Nothing happens: the tray menu shows Ctrl+Q beside Quit, but the DyoSnap windows do not handle that key. Report as a finding if a quit is expected. |  |

## HOME Home window

Source: src/app/home_view.rs, src/app/home_art.rs, src/app/files.rs, src/app/events.rs, src/app/window.rs, src/settings.rs, src/main.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| HOME-01 | S | Delete ~/.config/DyoSnap/settings.json while DyoSnap is not running. Start DyoSnap. | The home window opens. Heading "Capture something", line "Screenshots and screen recordings stay on this computer. Nothing is uploaded." Four tiles "Capture Area", "Capture Full Screen", "Capture Window", "Record Video". Buttons "Timed Capture (5 s)" and "Open Picture…". A "…" button. Section "Recent" with link "Open folder". Below it the checkbox "Show this window at every start" with only little space under it: the window is 980 x 588 below the title bar. |  |
| HOME-02 | F | Fresh settings. Read the keys shown on the home tiles and on the timed button. | The key stands on a second line under each name: Super+Shift+C, Super+Shift+F, Super+Shift+W, Super+Shift+V. Timed shows Super+Shift+T. If the desktop assigned other keys, its keys are shown. |  |
| HOME-03 | S | Click the tile "Capture Area" and drag an area. | The home window closes first. After the drag the editor opens with that area. |  |
| HOME-04 | S | Click the tile "Capture Full Screen". | The editor opens with the whole screen. No DyoSnap window is in the picture. |  |
| HOME-05 | S | Click the tile "Capture Window". Pick a window (GNOME: desktop picker, KDE: click the highlighted window). | The editor opens with that window. |  |
| HOME-06 | S | Click the tile "Record Video". | The home window closes and the record area with its panel ("Record" button) appears. Press Esc: no window stays open. |  |
| HOME-07 | S | Click "Timed Capture (5 s)". | The home window closes. About 5 s later the whole screen is taken and the editor opens. |  |
| HOME-08 | S | Click "Open Picture…" and choose test.png. | A file dialog opens with png, jpg, jpeg, mp4, mov selectable. The editor opens with test.png and its file name in the top bar. |  |
| HOME-09 | F | Click "…" (tooltip "More"). | Menu rows in this order: Capture Previous Area, separator, Open Picture…, Open from Clipboard, Open Latest Image, Open Saved Snaps Folder, separator, Settings…, separator, Quit DyoSnap. Settings… shows Ctrl and comma. |  |
| HOME-10 | F | Take one area screenshot, open the home window, choose "…" then "Capture Previous Area". | The same area is taken again without dragging and opens in the editor. |  |
| HOME-11 | F | Choose "…" then "Settings…". Close it. Then press Ctrl+comma in the home window. | The settings window opens both times with the tabs General, Screenshots, Video, About. |  |
| HOME-12 | F | Choose "…" then "Quit DyoSnap". | The window and the menu bar or tray icon disappear. No dyosnap process is left. |  |
| HOME-13 | S | Delete or empty the save folder (~/Pictures/DyoSnap) and the video folder (~/Videos). Open the home window. | Under "Recent" the text "Nothing saved yet." is shown. No thumbnails. |  |
| HOME-14 | S | Copy 4 pictures and 1 MP4 into ~/Pictures/DyoSnap one after the other (use touch so the times differ, MP4 last but one). Open the home window. | Exactly 3 thumbnails, newest first, each with its file name below. A video shows its first frame with a round play mark. |  |
| HOME-15 | S | Click a picture thumbnail. Then close it, open the home window and click a video thumbnail. | The picture opens in the editor. The video opens in the video window. |  |
| HOME-16 | F | Set Settings > Video > Save folder to another folder. Put a newer MP4 there. Put a GIF there and in the save folder too. Open the home window. | The MP4 from the video folder is listed with the pictures, sorted by time. GIF files are never listed. |  |
| HOME-17 | F | Put a text file renamed to broken.png into the save folder. Open the home window. | Its thumbnail box says "No preview". Clicking it shows the message "Could not open the picture: …". |  |
| HOME-18 | F | With the home window open, delete the newest listed file in Files. Click its thumbnail. Then close the home window and open it again. | The click shows "Could not open the picture: …" (picture) and does not crash. After reopening the thumbnail is gone. |  |
| HOME-19 | F | Click the link "Open folder". Then "…" > "Open Saved Snaps Folder". Also delete the save folder first once. | Files opens the save folder both times. A missing folder is created. |  |
| HOME-20 | F | Start an area capture and, while the overlay is up, check no home window is visible. Press Esc. | The capture is cancelled. No DyoSnap window comes back. |  |
| HOME-21 | F | Rest the mouse over a thumbnail and right click it. | The thumbnail shows a hover look. No context menu appears (thumbnails have no context actions). |  |
| HOME-22 | S | Fresh settings. Look below Recent. Click the label "Show this window at every start", click the box, then Tab to it and press Space. Close and reopen the window. Check settings.json. Repeat the look in light mode, and on GNOME with the extension off (tray card shown). | A ticked box below the thumbnails, visible without scrolling in the default window (with the tray card after scrolling). Box and label both toggle it, the keyboard too, with a focus ring. show_start_window in settings.json follows at once and the state is kept. |  |

## EDIT Editor

Source: src/editor.rs, src/doc.rs, src/app/editor_view.rs, src/app/views.rs, src/app/files.rs, src/app/last_edit.rs, src/app/theme.rs, src/platform/linux/clipboard.rs, src/platform/linux/wl_clipboard.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| EDIT-01 | S | Fresh settings. Take an area screenshot. | Editor opens. Top bar: undo and redo (grey), camera button, file name "Snap YYYY-MM-DD HH-MM-SS" with chip PNG, below it "On the clipboard · W × H · N%", buttons Save, Copy, "…". Tool pill at the bottom. Arrow tool is selected (blue), colour is red. |  |
| EDIT-02 | S | Press A. Drag on the picture. | A red arrow from the start point to the release point, head at the release point. It has a handle at each end. |  |
| EDIT-03 | F | Press L. Drag. | A straight red line with a handle at each end. |  |
| EDIT-04 | S | Press R. Drag. Then drag a second one while holding Shift. | First a red rectangle outline. The second one is a square. A dashed frame with 4 handles is around the last one. |  |
| EDIT-05 | F | Press O. Drag. Then drag with Shift. | First an oval, then an exact circle. |  |
| EDIT-06 | F | Press P. Draw a curve. Then click once without moving on an empty spot. | A freehand red line follows the pointer. A click without a drag adds nothing or a single dot; report which. |  |
| EDIT-07 | S | Press H. Choose yellow. Drag over text in the picture. Then drag with Shift. | A wide see-through stroke. Dark text below stays readable. With Shift the stroke is one straight line. |  |
| EDIT-08 | S | Press T. Click the picture, type abc, press Shift+Enter, type def, press Enter. | Two lines of red text abc and def stay where clicked. The dashed text box is gone. |  |
| EDIT-09 | F | Press T. Click, type xyz, press Esc. Click another spot and press Enter without typing. | Esc keeps xyz (it does not discard). The empty box adds no shape. |  |
| EDIT-10 | F | Double click an existing text, change it, press Enter. Double click again, delete all characters, press Enter. | The text changes in place. After clearing, the text shape is removed. Ctrl+Z brings it back. |  |
| EDIT-11 | S | Press C. Drag from an empty spot onto an object, type here, press Enter. | The text stands at the start point. An arrow runs from it to the object. |  |
| EDIT-12 | F | Press C. Click once on an object, type note, press Enter. Then double click the text and change it. | Arrow tip is at the click, text sits up and left of it. Double click edits the text and keeps the arrow. |  |
| EDIT-13 | S | Press N. Click 3 times. | Red circles with white numbers 1, 2, 3. |  |
| EDIT-14 | F | Select marker 2, press Delete, click a new spot. Choose yellow and click again. | The new marker is 4 (highest plus one). The yellow marker has a black number. |  |
| EDIT-15 | S | Press B. Drag tightly around a line of text. Then drag a second area with Shift. | The area turns into soft colour blocks: no letter can be read, also zoomed in. The second area is a square. Changing colour does not change a blur. |  |
| EDIT-16 | S | Click the colour button (tooltip "Colour"). Pick each of Red, Orange, Yellow, Green, Blue, Purple, Pink, White, Grey, Black once and draw a line. | The popover shows 10 swatches with these tooltips and "Custom…". Each line has the chosen colour. The popover closes after a pick. The current swatch has a blue ring. |  |
| EDIT-17 | F | Colour button > "Custom…". Pick a half transparent colour. Draw a rectangle. | A colour picker opens inside the popover. The rectangle has that colour and is see-through. |  |
| EDIT-18 | S | Move the slider "Thickness and text size" to the left end, draw a line, a text and a marker. Move it to the right end and draw them again. | Lines, text and markers are clearly thicker and larger at the right end. |  |
| EDIT-19 | F | Draw a rectangle. While it is selected, pick blue, then drag the thickness slider from the left end to the right end in one slow drag and release. Press Ctrl+Z once, then once more. Redo both. Drag the slider twice with a release in between and press Ctrl+Z once. Then open Colour > "Custom…", drag once across the colour field, close the popover and press Ctrl+Z once. | The selected rectangle turns blue and thicker while dragging. The first Ctrl+Z takes back the whole slider drag, the second the colour blue. Of two drags only the second is taken back. One drag in the colour picker is one step too. |  |
| EDIT-20 | F | Choose green and width at the right end. Quit DyoSnap, start it, open a picture and draw. | Colour and width are still green and wide. |  |
| EDIT-21 | S | Draw a rectangle and an arrow. Click the arrow, drag it. Click the rectangle outline and drag it. | A click selects a shape (handles or dashed frame). Dragging moves it. The inside of an empty rectangle is not a hit. |  |
| EDIT-22 | F | Select a shape, press Esc. Select again and click an empty spot. | The selection frame and handles disappear. The shape stays. |  |
| EDIT-23 | F | Drag an end handle of an arrow. Drag a corner handle of a rectangle, then an oval and a blur area with Shift. | The dragged end or corner follows, the opposite one stays. With Shift the box becomes square or circle. Text, pen, highlighter and markers have no handles. |  |
| EDIT-24 | S | Select a shape and press Delete. Select another and press Backspace. | Each selected shape disappears. |  |
| EDIT-25 | S | Draw 3 shapes. Press Ctrl+Z 3 times, then Ctrl+Shift+Z twice. Then use the round undo and redo buttons. | Shapes vanish and return in order. Buttons are grey when nothing is left to undo or redo. A new shape after undo disables redo. |  |
| EDIT-26 | F | Press N and click 45 times. Press Ctrl+Z until the undo button is grey. | Exactly 40 steps can be undone. 5 markers remain. |  |
| EDIT-27 | S | Draw an arrow. Press X, drag a frame around part of the picture, press Enter. | Outside of the frame is dimmed, its size "W × H" is shown. After Enter the picture has that size, the status line shows it, the arrow is in the right place and still movable. |  |
| EDIT-28 | F | Press X, drag a frame, click "Cancel". Drag again, press Esc. Drag again, click "Crop". Press Ctrl+Z. | Cancel and Esc remove the frame without change. Crop applies. Undo restores the full picture. |  |
| EDIT-29 | F | Press X. Drag a tiny frame of 2 to 3 pixels. Then drag a frame and, before applying, press the key A. Press X, drag a frame and press the key T; press Esc. Press X, drag a frame and click the Rectangle button in the pill. Then press Enter. | No frame and no dimming remain in any case, the matching pill button is blue. Enter afterwards crops nothing. The picture is not changed. |  |
| EDIT-30 | S | Click "Resize picture" in the pill. Click "50%", then "Resize". | A dialog "Resize picture" with Width, Height (px), switch "Keep proportions" (on), 25%, 50%, 75%, Cancel, Resize. After Resize the status line shows half the size. |  |
| EDIT-31 | F | Open the dialog, type a new Width, press Enter. Turn "Keep proportions" off and type a Height. Open again and press Esc, then Cancel, then click outside. | Height follows Width while the switch is on. With the switch off only one value changes. Enter in a number field applies. Esc, Cancel and a click outside close without change. |  |
| EDIT-32 | F | Draw a shape, resize to 75%, try to select the shape, then press Ctrl+Z. | After resizing the shape is part of the picture and cannot be selected. Undo restores size and the movable shape. |  |
| EDIT-33 | F | Press Ctrl+plus 3 times, Ctrl+minus once, Ctrl+0. Zoom in again and click the size "W × H · N%" in the status line. | The percent value rises, falls, and returns to the fit value. A click on the size also fits. The interface itself does not get bigger. |  |
| EDIT-34 | F | Hold Ctrl and scroll over the picture (or pinch). Then scroll without Ctrl. | Zoom changes around the pointer. A plain scroll moves the zoomed picture. The picture cannot be moved out of view. | mouse wheel or trackpad |
| EDIT-35 | F | Press A, R, L, O, P, H, T, C, N, B, X one by one. Hover each pill button. | The matching button turns blue each time. Tooltips are "Arrow (A)", "Rectangle (R)", "Line (L)", "Oval (O)", "Pen (P)", "Highlighter: Shift draws a straight line (H)", "Text (T)", "Arrow with text: drag onto the object, then type (C)", "Numbered marker: each click places the next number (N)", "Blur (B)", "Crop (X)", "Resize picture". |  |
| EDIT-36 | F | Start a text box and type rotbx. Commit. Click the file name and type abc. | Letters go into the text or the name. The selected tool does not change. |  |
| EDIT-37 | S | Draw an arrow. Wait 1 s. Keep DyoSnap focused, then run wl-paste -t image/png > /tmp/c.png and view it. | The status shows "Updating the clipboard" and then "On the clipboard". The pasted picture contains the arrow, size equals the status line size. |  |
| EDIT-38 | F | After "On the clipboard", copy some text in another app and look at the editor. | The status stays "On the clipboard" (Linux cannot see other copies). The next edit copies the picture again. |  |
| EDIT-39 | S | Draw a shape and press Ctrl+C (or click Copy). Paste into another app. | The editor window closes. The clipboard holds the picture with the shape. No file is added to the save folder. |  |
| EDIT-40 | S | Draw a shape, press Ctrl+W. Open the home window and choose "…" > "Open Latest Image". | The same picture opens with the same file name. The shape can still be selected, moved and deleted. |  |
| EDIT-41 | F | Crop and add shapes, close with the window close button, quit DyoSnap, start it, choose Open Latest Image. | The cropped picture with movable shapes is back. |  |
| EDIT-42 | F | After editing and closing, take a new screenshot, close it, choose Open Latest Image. | The new screenshot opens. The old edit is gone. |  |
| EDIT-43 | F | Draw a shape and, with the editor open, quit with "…" > "Quit DyoSnap". Start DyoSnap and choose Open Latest Image. | The same picture with the shape is back. The shape can be selected and moved. |  |
| EDIT-44 | F | Draw a shape. Without closing, use "…" > "Open Picture…" and open test.png. Close it and choose Open Latest Image. | test.png opens in the editor without a question. Open Latest Image shows the first picture with its shape, because test.png was not edited. If test.png is edited too, Open Latest Image with test.png open swaps the two. |  |
| EDIT-45 | S | Click the camera button (tooltip "New capture"). | Menu: Capture Area, Capture Previous Area, Capture Full Screen, Capture Window, Timed Capture (5 s), Record Video, separator, Open Picture…, Open from Clipboard, Open Latest Image, with their keys. Choosing Capture Area closes the editor and starts a capture. |  |
| EDIT-46 | F | Click the "…" button on an unsaved screenshot. | Rows: Save As…, Open in Default App, Close (Ctrl+W), separator, Open Picture…, Open Saved Snaps Folder, Settings… (Ctrl+,), separator, Quit DyoSnap. No "Show in Files" and no "Copy File Path". |  |
| EDIT-47 | F | Press T, type abc and without pressing Enter press Ctrl+S. | The saved file contains the text abc. |  |
| EDIT-48 | S | Draw a shape. Without closing the editor, take a new area screenshot. Close it and choose Open Latest Image. Repeat with After screenshot set to Copy to clipboard only. | The new capture works without a question. Open Latest Image shows the new capture, not the first picture. This is on purpose: a new capture replaces the stored edit. |  |
| EDIT-49 | F | Draw a shape. Without closing the editor, record a short video, close the video window and choose Open Latest Image. | The picture with its shape is back. |  |
| EDIT-50 | F | Draw a shape and, with the editor open, choose Quit in the tray menu. Start DyoSnap again and choose Open Latest Image. | The picture with its shape is back. DyoSnap quits without a noticeable delay. |  |
| EDIT-51 | S | Open a picture at least 2500 px wide with small text, a headline about 100 px high and a face. Blur tightly around the headline, the face and a small word, then add one area over a whole paragraph and one over most of the picture. Wait for the clipboard, run wl-paste -t image/png > /tmp/c.png, then press Ctrl+S and view both files at 100 %. | No letter, number or face can be made out in any area. Editor, saved file and clipboard look the same. Nothing outside the areas changes. Small areas still look blurred, not like one flat box. |  |
| EDIT-52 | S | Open a picture in the editor. In Text Editor or Kate copy two lines of text. Back in DyoSnap press T, click the picture, press Ctrl+V, then Enter. Copy the text again, because the edit has put the picture on the clipboard. Click the file name, select all, press Ctrl+V, press Enter. | Both lines appear in the text box and stay on the picture. The file name field takes the pasted text too. |  |
| EDIT-53 | F | With no text box open, copy text in another app and press Ctrl+V in the editor. Then copy a picture in another app and press Ctrl+V again. Then press Ctrl+C. | Ctrl+V does nothing both times: no shape, no new window, same tool, no error. Ctrl+C closes the editor and the clipboard holds the edited picture, as before. |  |
| EDIT-54 | F | Press T, click, type abc, press Ctrl+A and Ctrl+C. With the box still open, paste into another app. Then back in DyoSnap press Ctrl+X, Ctrl+V and Enter. | The other app gets the text abc, not a picture, and the editor stays open. Ctrl+X and Ctrl+V take the text out and put it back. After Enter abc is on the picture and the picture is on the clipboard again. |  |

## FILE Open, save and files

Source: src/app/files.rs, src/app/events.rs, src/app/frame.rs, src/settings.rs, src/app/capture/mod.rs, src/platform/*/clipboard.rs, src/platform/macos/open_panel.rs, src/platform/macos/system.rs, src/platform/linux/instance.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| FILE-01 | S | Take a screenshot and click Save (tooltip shows the folder and Ctrl+S). | The editor closes. A notification "Saved" with the path appears. ~/Pictures/DyoSnap has "Snap YYYY-MM-DD HH-MM-SS.png". |  |
| FILE-02 | S | Open Picture… with a PNG from outside the save folder, draw, press Ctrl+S. | The original file is unchanged. A new file with the same name is in the save folder and contains the drawing. |  |
| FILE-03 | F | Open a PNG that lies in the save folder, draw, press Ctrl+S. Count the files. | The same file is overwritten. No new file. |  |
| FILE-04 | F | Put a.png into the save folder and a different a.png into ~/DyoTest. Open the one in ~/DyoTest and press Ctrl+S. Repeat once. | New files "a (2).png" and "a (3).png". a.png is unchanged. |  |
| FILE-05 | S | Take a screenshot, click the file name (tooltip "File name"), press Ctrl+A, type report, press Enter, press Ctrl+S. | The save folder has report.png. Enter only ends the name field. |  |
| FILE-06 | F | Name a screenshot a/b:c and save. Name another with only spaces and save. | The first file is a-b-c.png. The second gets a "Snap YYYY-MM-DD HH-MM-SS" name. |  |
| FILE-07 | F | Open a saved file from the save folder, change its name in the top bar, save. | A new file with the new name is written. The old file stays (there is no rename of files on disk). |  |
| FILE-08 | S | Click the chip PNG next to the name (tooltip "Click to switch between PNG and JPG"), then save. | The chip says JPG. The file ends in .jpg and file(1) reports JPEG. Settings > Screenshots > Image file format now says JPEG. |  |
| FILE-09 | S | "…" > "Save As…". Change name and folder, save. | A save dialog opens in the save folder with "<name>.png" filled in. The file is written there and the editor closes. |  |
| FILE-10 | F | Save As with a name ending in .jpg while the format is PNG. | The file is a real JPEG (check with file). |  |
| FILE-11 | F | "…" > "Save As…", then cancel the dialog. | No file is written. The editor stays open with all shapes. |  |
| FILE-12 | F | Make a folder read only (chmod 500), set it as save folder, take a screenshot and press Ctrl+S. | A message "Could not save: …" shows and the editor stays open. Restore with chmod 700. |  |
| FILE-13 | S | Draw on a screenshot and press Ctrl+W. Look at the save folder. | No question is asked. No file is written. Open Latest Image brings the drawing back. |  |
| FILE-14 | F | Save a screenshot, open it from Recent, look at the "…" menu, choose "Show in Files". | The file manager opens the folder with the file selected (GNOME: Files, KDE: Dolphin). The row is named "Show in Files" on both. |  |
| FILE-15 | F | In the same menu choose "Copy File Path" and paste into a text field. | The message "Copied the file path" shows. The pasted text is the full path of the file. |  |
| FILE-16 | F | "…" > "Open in Default App" on a picture with a shape. | The default image viewer opens a PNG copy that contains the shape. The editor stays open. |  |
| FILE-17 | S | Open Picture… and choose a JPG, then a PNG. | Each opens in the editor with the file stem as name and the picture size in the status line. The status says "Not on the clipboard" until an edit. |  |
| FILE-18 | F | Open Picture… and press Cancel. | Nothing opens and nothing crashes. Without a window before, no window appears. |  |
| FILE-19 | F | Open a text file renamed to x.png. | A message starting "Could not open the picture:" shows. |  |
| FILE-20 | S | Copy a picture in another app. Choose "Open from Clipboard". | The editor opens with that picture, name from the template, status "On the clipboard". |  |
| FILE-21 | F | Copy plain text. Choose "Open from Clipboard". | A message "There is no picture on the clipboard" shows. |  |
| FILE-22 | S | Quit DyoSnap. Delete ~/.config/DyoSnap/latest-capture.png, latest-edit.json and latest-edit.png. Start and choose Open Latest Image with an empty save folder. Then put one PNG there and choose it again. | First the message "No screenshot taken yet". Then the newest PNG from the save folder opens. |  |
| FILE-23 | S | Run dyosnap ~/DyoTest/test.png. Then in the file manager use Open With > DyoSnap on an MP4. | The running DyoSnap shows the PNG in the editor, then the MP4 in the video window. Only one process is left. |  |
| FILE-24 | F | Quit DyoSnap. Run dyosnap ~/DyoTest/test.png. | DyoSnap starts and the editor shows test.png. |  |
| FILE-27 | F | Take a screenshot, save it, delete the file in Files, then Open Latest Image and press Ctrl+S. | The picture returns. Save writes a new file again. |  |
| FILE-28 | F | Take an area screenshot, save it, run file on it. | The pixel size equals the status line size. |  |
| FILE-29 | F | Set Settings > Screenshots > Copy the path on and Copy the image on. Take a screenshot, click Copy, paste into a text field and into an image app. | A file is saved in the save folder. The clipboard holds the picture only (wl-paste -l shows image/png). |  |
| FILE-30 | F | Copy the image off, Copy the path on. Take a screenshot, click Copy, paste into a text field. | A file is saved. The pasted text is its path. The editor closes. |  |
| FILE-31 | F | Copy the image off and Copy the path off. Take a screenshot and click Copy. | A message "Could not copy the picture" shows and the editor stays open. The status says "Not on the clipboard". |  |

## VID Video window

Source: src/video.rs, src/app/video_view.rs, src/app/files.rs, src/app/events.rs, src/platform/*/recording.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| VID-01 | S | Record an area for about 10 s and stop. | The video window opens, always dark. Top: camera button, file name "Snap YYYY-MM-DD HH-MM-SS", chip MP4, buttons "Save as MP4", "Copy" (blue), "…". Bottom: play button, timeline with 8 small pictures, time "00:00 / 00:10". The first frame is shown. |  |
| VID-02 | S | Open ~/DyoTest/clip.mp4 (10 s with tone). Click play, pause at about 5 s, play again and let it run to the end. Then press Space twice. | Picture and time advance, sound is heard. After the pause the picture moves on at once, matches the time and reaches the last frame. Pause stops both. Space does the same as the button. Tooltips "Play (Space)" and "Pause (Space)". |  |
| VID-03 | F | Let the video play to the end, then press play again. | It stops at the end. The next play starts at the beginning. |  |
| VID-04 | S | Click in the middle of the timeline. Then drag the red playhead. | The frame and the time follow. Dragging does not move the trim handles. |  |
| VID-05 | S | Drag the left handle to 2 s and the right handle to 5 s. | Outside parts are dimmed. The time shows the length of the chosen part "/ 00:03". Play runs only from 2 s to 5 s, and the picture moves from the start. |  |
| VID-06 | F | Drag the left handle past the right one. | The handles never cross or overlap. At least 0.2 s stay selected. |  |
| VID-07 | S | Trim to about 3 s and click "Save as MP4". | The button reads "Saving…" and is disabled, then the window closes with notification "Saved". ~/Videos has a new .mp4. ffprobe shows about 3 s. |  |
| VID-08 | S | Record, do not trim, press Ctrl+S. | ~/Videos has one new .mp4 with the full length. The window closes. |  |
| VID-09 | S | Record and click "Copy" (or Ctrl+C). Paste in Files. | The video is saved in ~/Videos. The window closes. Paste creates a copy of that file. |  |
| VID-10 | F | Set Settings > Video > Autosave movies on, record, then click Copy. Count files. | One file exists from right after the recording. Copy adds no second file and puts that file on the clipboard. |  |
| VID-11 | S | Set Save as to "QuickTime (.mov)". Record and save. | The button reads "Save as MOV", chip MOV. The file ends in .mov and ffprobe reads it. |  |
| VID-12 | S | Set Save as to "Animated GIF (.gif)". Record 5 s and save. | The button reads "Save as GIF". A .gif file of about 5 s is in the video folder. It animates in a loop and has no sound. |  |
| VID-13 | F | GIF with frame rate 5 fps, GIF size 50%. Save a recording. Run ffprobe. | Frame rate 5 fps, width and height about half of the recording. |  |
| VID-14 | F | GIF quality High, then Low, saving the same clip each time. | The Low file is smaller than the High file. |  |
| VID-15 | F | Open clip.mp4, set Save as MOV, save without trimming. | A .mov with the same length and codec (ffprobe) is written to the video folder without long encoding. |  |
| VID-16 | F | Open a MP4 from ~/DyoTest, do not trim, click "Save as MP4". | No new file is made in the video folder. A notification "Saved" shows and the window closes. |  |
| VID-17 | F | Open a MP4 from ~/DyoTest, trim and save. | A new file with the same name is in the video folder. The original is unchanged. |  |
| VID-18 | S | Record, click the file name, press Ctrl+A, type demo, press Enter, save. | The video folder has demo.mp4. Enter only ends the name field. |  |
| VID-19 | F | Autosave movies on. Record. Change the name to demo2 and click Save. | A file demo2.mp4 exists, next to the autosaved one. The window closes with a notification "Saved". |  |
| VID-20 | F | Save the same name twice (two recordings both named demo). | Second file is "demo (2).mp4". |  |
| VID-21 | F | Autosave movies off. Record, then press Ctrl+W. Check the video folder and Recent. | The window closes without a question. No file is saved. The recording is not listed. |  |
| VID-22 | F | Click "…" before and after saving (autosave on for the saved state). | Unsaved: Open in Video Player, Close (Ctrl+W), Open Picture…, Open Saved Snaps Folder, Settings…, Quit DyoSnap. Saved: also Show in Files and Copy File Path. |  |
| VID-23 | F | On a saved video use "Show in Files", "Copy File Path" and "Open in Video Player". | The file is selected in the file manager. The path is pasted as text. The default player opens the file. |  |
| VID-24 | F | Set the video folder to a read only folder. Record and click Save. | A message "Could not save the video: …" shows. The window stays open. No empty file is left. |  |
| VID-25 | F | Open a text file renamed to bad.mp4. | No crash. The picture area reads "Preview and trimming need ffmpeg (install ffmpeg with your package manager). You can still save the video or open it in Video Player." (also with ffmpeg present, report that wording). The play button is greyed and there is no timeline. |  |
| VID-26 | F | On Linux rename /usr/bin/ffmpeg away (restore after), restart DyoSnap and open clip.mp4. | No video window. The file opens in the default video player. | sudo |
| VID-27 | F | Click the camera button in the video window. | The same new capture menu as in the editor. Choosing Capture Area closes the video and starts a capture. |  |
| VID-28 | F | Resize the video window by dragging an edge and a corner. | The window resizes freely, the video stays centred with its proportions. Controls stay usable at the smallest size. |  |
| VID-29 | F | Play a video, then close the window while it plays. | The sound stops at once. |  |
| VID-30 | F | Record a 2 s video and open it. | The timeline shows pictures, play and trim work. |  |
| VID-31 | F | Turn Autosave movies on and record. Click the toast "Saved to …" in the video window. | Hovering it reads "Show in Files". A click shows the saved file in the file manager. The toast goes by itself after a few seconds. |  |
| VID-32 | F | Open ~/DyoTest/clip.mp4, change the name to copy1 and click "Save as MP4" without trimming. | copy1.mp4 is in the video folder. The original is unchanged. A notification "Saved" shows and the window closes. |  |

## PREF Settings window

Source: src/settings.rs, src/prefs.rs, src/prefs_view.rs, src/app/window.rs, src/app/linux.rs, src/app/capture/look/panel.rs, src/app/capture/mod.rs, vendor/sctk-adwaita/

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| PREF-01 | S | Open Settings (Ctrl+comma from the home window). | Window 480 x 600 with a title reading DyoSnap, a vertical bar, then General, which follows the tab. Tabs General, Screenshots, Video, About. Not resizable. No minimize or maximize (KDE may draw them disabled). Known, not a failure: on KDE the minimize button is active and works, because winit 0.30.13 does not implement set_enabled_buttons on Wayland. |  |
| PREF-02 | F | Close Settings with Ctrl+W, open it, close it with the close button. Press Ctrl+comma twice. | Both ways close it. Only one settings window exists. |  |
| PREF-03 | F | Fresh settings. Read every value on General. | Launch at login off, Show start window at launch on, Sound effects off, Appearance System, Filename template "Snap %Y-%m-%d %H-%M-%S", Apply to reopened files off, "Reset all settings". No Permissions card. The whole tab fits without scrolling. |  |
| PREF-04 | F | Turn Launch at login on, reopen Settings, then turn it off. | The switch stays on and ~/.config/autostart/io.github.pschu13r.DyoSnap.desktop exists with "--background". After off the file is gone. |  |
| PREF-06 | S | Set Appearance to Light, then Dark, then System. | Settings, home window and editor change at once. Video window and capture overlay stay dark. System follows the desktop look. |  |
| PREF-07 | S | Set Filename template to %T_%Y%m%d_%R_%%. Take a screenshot and save. Record and save. | Files are named like Screenshot_20261224_a1b2c_%.png and Screencast_20261224_x9y8z_%.mp4 (5 random characters). |  |
| PREF-08 | F | Template %y %H%M%S a/b:c %q. Save a screenshot. Then clear the field and save another. | First name has two digit year and time, / and : become -, %q stays as text. With an empty template the name is "Snap YYYY-MM-DD HH-MM-SS". |  |
| PREF-09 | F | Apply to reopened files off: open test.png. Close. Turn it on and open test.png again. | Off: the name is test. On: the name follows the template. |  |
| PREF-10 | S | Change several settings, then click Reset. Check all tabs. | All values are back to defaults at once, without a question. Extra folders are gone. Saved files stay. Launch at login keeps its state. |  |
| PREF-11 | S | Fresh settings. Read every value on Screenshots. | After screenshot "Open DyoSnap editor", Timed capture after 5 s, Image file format PNG, JPEG quality 90%, Save folder ~/Pictures/DyoSnap, More folders "Optional, up to 9", Autosave off, Shrink Retina snaps off, Copy the image on (no PNG or TIFF choice), Copy the path off, External image editor Default App. |  |
| PREF-14 | F | Move Timed capture after to 1 s, then 30 s. Look at the home button and the Shortcuts list. | The slider stops at 1 and 30. Button and row show "(1 s)" and "(30 s)". The capture waits that long. |  |
| PREF-15 | S | Image file format = JPEG. Take a screenshot and save. | The file ends in .jpg and file reports JPEG. The editor chip says JPG. |  |
| PREF-17 | S | Save folder > "Choose…" and pick ~/DyoTest/shots. Save a screenshot. | A folder dialog opens. The row shows the path with ~. Hover shows the full path. The file lands there and Recent shows it. |  |
| PREF-18 | S | Autosave screenshots on. Take a screenshot and close the editor with Ctrl+W. | The file exists in the save folder right after the capture. "…" offers Show in Files. |  |
| PREF-19 | F | Autosave on. Take a screenshot, draw, press Ctrl+S. | The autosaved file is overwritten with the drawing. No second file. |  |
| PREF-20 | F | Shrink Retina snaps on. Take a 400 x 300 point area screenshot and read the size. Repeat with the switch off. | On: about 400 x 300 pixels. Off: about 800 x 600. | scale 200% |
| PREF-22 | F | Turn Copy the image off. Take a screenshot (Copy path off). | The editor opens and the status says "Not on the clipboard". The old clipboard content is unchanged. |  |
| PREF-23 | F | Autosave on, Copy the path on, Copy the image off. Take a screenshot. Paste into a text field. | The text is the path of the saved file. The status says "Path on the clipboard". |  |
| PREF-24 | F | External image editor: open the list. | The list has Default App and Choose…. |  |
| PREF-25 | F | External image editor > "Choose…" and pick a .desktop file of an image editor. Use the "Open in …" row. Restart and check. | The dialog (KDE title "Choose an Editor") starts in /usr/share/applications. The setting shows the Name from the .desktop file. The editor opens with the picture. |  |
| PREF-26 | S | More folders > "Add folder", pick ~/DyoTest/work. | A row with a folder icon, the path and a "Remove this folder" cross appears above. A row "To work" appears under Shortcuts, "Not set". |  |
| PREF-27 | F | Add the save folder as extra folder. Add ~/DyoTest/work a second time. | Nothing is added in both cases. |  |
| PREF-28 | F | Add 9 different folders. | After the ninth the "Add folder" button is disabled. |  |
| PREF-29 | F | With 3 folders give each a shortcut in the desktop settings. Remove the middle folder. Add a new one. | The others keep their shortcuts and still save into their folders, and the files of the removed folder stay. The removed shortcut does nothing. The new folder has "Not set". |  |
| PREF-32 | F | Make the extra folder read only and use its shortcut. Restore after. | No file is written. The picture is still on the clipboard. No crash. |  |
| PREF-33 | F | Open Settings > Screenshots and read the Shortcuts defaults. | With desktop shortcuts: keys as the desktop has them (suggested Super+Shift+C, G, F, T, W, E; clipboard Not set), rows not clickable, hint "Your desktop manages global shortcuts. Change them in GNOME Settings › Apps › DyoSnap or KDE System Settings › Shortcuts." |  |
| PREF-38 | F | Click "Change Shortcuts…" below the list, if shown. | The desktop opens its shortcut page. After a change there, the list and the home tiles show the new keys. | desktop portal that offers it |
| PREF-40 | S | Read every value on Video with fresh settings. | Recording frame rate 15 fps, Recording quality High, Save as MPEG-4 (.mp4), no GIF rows, Save folder ~/Videos, Autosave movies off, Record video Super+Shift+V, the other two Not set. A Fedora system with only ffmpeg-free shows the note "Larger files: this ffmpeg has no x264 (see README)." |  |
| PREF-41 | S | Recording frame rate 30 fps. Record 5 s and save. Run ffprobe. | ffprobe shows 30 fps. The record panel summary also says 30 fps. Choices are 10, 15, 24, 30, 60. |  |
| PREF-43 | F | Save as = Animated GIF (.gif). | Three rows appear: GIF frame rate 10 fps, GIF quality High, GIF size 100%. |  |
| PREF-44 | F | GIF: set recording rate 60, move GIF frame rate to the maximum. Then set recording rate 10. Then 30 again. | Maximum is 30 fps. With recording rate 10 the slider shows 10. With 30 the old value returns. |  |
| PREF-45 | F | Move GIF size to both ends and GIF quality to Medium. | Size stops at 10% and 100%. Values stay after reopening. |  |
| PREF-46 | S | Video > Save folder > "Choose…" and pick another folder. Record and save. | The file is written to the new folder. |  |
| PREF-47 | S | Autosave movies on. Record 5 s. | The file is in the video folder as soon as the video window opens. The window stays open. |  |
| PREF-50 | F | Choose an Audio input in the record panel, then restart and open the panel. | The panel summary shows the device, also after restart. Choosing "Do Not Record Audio" shows "No audio". | microphone |
| PREF-51 | S | Change one value on each tab, quit DyoSnap, start it, open Settings. | All values are kept. ~/.config/DyoSnap/settings.json holds them. |  |
| PREF-52 | F | Quit. Write {"sound": "yes"} (wrong type) into settings.json. Start DyoSnap and open Settings. | DyoSnap starts, all values are defaults and the home window shows (the default). A start alone need not touch the broken file; the next save overwrites it without a warning or backup. |  |
| PREF-53 | F | Quit. Cut settings.json in the middle. Start DyoSnap. | It starts with defaults and does not crash. |  |
| PREF-54 | F | Quit. In settings.json set "appearance": "Sepia" and keep other changed values. Start. | Appearance shows System. All other values are kept. |  |
| PREF-55 | F | Quit. Replace settings.json with {"welcomed": true, "gif_quality": 60, "video_format": "Gif"}. Start and open Settings > Video. | Old file loads: GIF size is 60% (old key). All other values are defaults. The home window shows at start with its box ticked (the file has no show_start_window). |  |
| PREF-56 | F | Quit. In settings.json add extra_dirs with a relative path, id 0, a double id, a double path and 12 valid entries. Start. | Only valid, unique entries are listed, at most 9. No crash. |  |
| PREF-57 | F | Quit. Set "hotkeys": false in settings.json. Start. | No global shortcut works. Menus and home tiles show no keys. |  |
| PREF-58 | F | Resize the home window, close it, reopen. Then quit, start and open it. | The size stays after close and also after a restart (window_size in settings.json). A maximized size is not saved. |  |
| PREF-59 | F | Run Settings on a screen less than 640 points high. | The window is lower than 600, the header stays and the content scrolls. A scroll bar shows while scrolling. | small screen mode |
| PREF-60 | S | Double click the Settings title bar, then click another tab: with the home window open, with Settings opened from the tray only, and after opening a picture while Settings is open. Then drag the title bar and double click the home window's title bar. | Settings stays 480 x 600, is never maximized and the tabs still react. It can be moved. The home window still maximizes and restores on a double click. On GNOME Maximize is greyed in the title bar's right click menu. |  |
| PREF-61 | S | Fresh settings. Open the home window and Settings > General side by side. Turn "Show start window at launch" off, then tick the home box "Show this window at every start" again, then untick it. Turn the switch on and off with the home window closed. Last, with the box off, quit and start, open Settings from the tray, turn the switch on, then quit and start. | Switch and box always show the same state, at once, and settings.json (show_start_window) follows. Turning the switch on opens no window at once; the next start shows the home window with its box ticked. |  |

## ABOUT About

Source: src/prefs_view.rs, src/about.rs, src/main.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| ABOUT-01 | S | Settings > About. | App icon, "DyoSnap", "Version 2.0.0" (or the version under test), the text "A lightweight, free and open-source app for screenshots and screen recordings. Nothing is ever uploaded.", buttons Website, Check for Updates, Report a Problem, the copyright line "© <year> <holder> · GPL-3.0-or-later" (holder as in README.md), "Provided as is, without warranty.", link Third-Party Licenses. |  |
| ABOUT-02 | F | Click Website, Check for Updates, Report a Problem. | The default browser opens https://github.com/pschu13r/dyosnap, then /releases, then /issues. |  |
| ABOUT-03 | F | Click Third-Party Licenses. | The installed THIRD_PARTY_NOTICES.txt opens in a text app. Without the file the page on GitHub opens. |  |
| ABOUT-05 | F | Look at the About tab in Light and Dark. | Icon and all texts are readable. In Dark the icon has a light blue camera on dark blue. |  |

## LOOK Look, windows and keyboard

Source: src/app/widgets.rs, src/app/theme.rs, src/app/editor_style.rs, src/app/window.rs, src/editor.rs, src/video.rs, src/platform/macos/editor_window.rs, src/platform/macos/home_window.rs, src/app/linux.rs, src/platform/linux/portal.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| LOOK-01 | S | Set the system to Light (Appearance System). Look at home, editor, settings and video window. | Home, editor and settings are light. The video window is dark. No unreadable text. |  |
| LOOK-02 | S | Set the system to Dark and repeat. | All windows are dark and readable. |  |
| LOOK-03 | F | Switch the system look while home, editor and Settings are open. | All change without restart, title bars too. |  |
| LOOK-04 | F | Make the home window as small as possible. | It stops at 900 x 440 content size. Tiles and buttons do not overlap. The page scrolls if needed. |  |
| LOOK-05 | F | Open a 200 x 120 picture. | The editor is 772 x 360 at least. The picture is shown at real size in the middle. Nothing overlaps. |  |
| LOOK-06 | F | Open a 3000 x 2000 picture and a tall 600 x 4000 picture. | The window takes at most 75% of the screen width and height. The whole picture is visible. |  |
| LOOK-07 | S | Resize the editor window larger and smaller, then maximize. | The picture keeps its proportions, stays centred, the free area has the stage colour. Bars and pill stay at the edges. |  |
| LOOK-08 | F | Open the colour popover, the New capture menu and the "…" menu at the smallest window size. | Menus are fully inside the window and usable. |  |
| LOOK-11 | F | Look at the top of home, editor and video window. | The normal desktop title bar is above the DyoSnap bar (KDE draws it, GNOME draws its own style). No empty gap for window buttons on the left. |  |
| LOOK-12 | S | Set display scaling to 200%. Open home, editor, video window, Settings. | Text and icons are sharp, all windows fit on the screen (1920 x 1080), a screenshot shows at the size it had on screen. | scale 200% |
| LOOK-13 | F | Set scaling to 150% and repeat. | Windows fit and nothing is cut off. | fractional scaling |
| LOOK-15 | F | Close the editor, take a screenshot again. Then close the editor and open a picture. | The window has a size made for the new picture, not the old one. It is on screen and focused. |  |
| LOOK-16 | F | Open the editor and press Tab repeatedly. Press Space or Enter on the focused button. Then click with the mouse. | A focus ring moves through undo, redo, camera, Save, Copy, "…", name, chip, size and the pill (a greyed button is skipped). The key press acts like a click. The ring goes away after a mouse click. |  |
| LOOK-17 | F | Tab to the thickness slider and use the arrow keys. | The width changes by one step per press. The focus stays on the slider. |  |
| LOOK-18 | F | Use only Tab, Enter and Esc on the home window, including the "…" menu. | Every tile and button gets a ring in order and can be activated. The page scrolls to the focused item. |  |
| LOOK-19 | F | In Settings use Tab, arrow keys on a slider, Enter on a popup, arrows and Enter in its list, Esc. | All controls are reachable. The popup list is usable by keyboard and Esc closes only the list. |  |
| LOOK-20 | F | Save a screenshot with a 150 character name. Open the home window and open the file. | The name is cut with "…" in the thumbnail and in the editor top bar. Buttons are not pushed out. |  |
| LOOK-21 | F | Use a file name of 300 characters and save. | A message "Could not save: …" shows and the editor stays open. No crash. |  |
| LOOK-22 | F | Set a very long folder path as save folder and add a folder with a very long name. | Paths and the "To …" row are cut with "…". Hover shows the full path. Switches and buttons stay in place. |  |
| LOOK-23 | F | Open a picture named with umlauts, emoji and spaces. Draw text with umlauts and save. | The name shows (emoji may be a box, report it). The saved text shows the umlauts. |  |

