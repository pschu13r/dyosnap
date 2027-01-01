# E2E checklist: macOS

Based on main 30873d6 (2026-12-26). The same function has the same ID in both lists. A new case takes the next free number; numbers are never reused.
Level S: smoke, run in every release test. Level F: full, run when the section is affected.

## Preparation

1. Fresh settings means: quit DyoSnap and delete ~/Library/Application Support/DyoSnap/settings.json.
2. Open the home window: it shows at every start unless "Show this window at every start" is off (settings.json: show_start_window). While DyoSnap runs, opening it again (open -a DyoSnap) shows no home window: use the menu bar icon, for example for Open Latest Image.
3. Install Homebrew ffmpeg in the VM for test files and ffprobe. DyoSnap itself uses the ffmpeg inside the app.
4. Make test files in ~/DyoTest: test.png 800 x 600 with text, a JPG, big and tall pictures, small.png 200 x 120, and clip.mp4: ffmpeg -f lavfi -i testsrc=size=1280x720:rate=30 -f lavfi -i sine -t 10 -pix_fmt yuv420p ~/DyoTest/clip.mp4
5. Set settings back to default after a case that changed them.

## INS Install, update, uninstall and start

Source: scripts/bundle.sh, scripts/build-ffmpeg.sh, macos/Info.plist, macos/DyoSnap.entitlements, src/main.rs, src/platform/macos/system.rs, src/about.rs, vendor/eframe/

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| INS-01 | S | Download DyoSnap-<version>.zip from GitHub Releases. Unzip it. Move DyoSnap.app to Applications. Open it. macOS blocks it: click Done. Open System Settings > Privacy & Security, click Open Anyway and confirm. | DyoSnap starts. A camera icon is in the menu bar. No Dock icon appears. The DyoSnap window opens with the heading Capture something. | clean VM without earlier DyoSnap data |
| INS-02 | F | On a fresh copy of the zip, instead of Open Anyway run: xattr -dr com.apple.quarantine /Applications/DyoSnap.app. Then open the app. | The app starts without the block dialog. | fresh download |
| INS-09 | F | Open the Apps view or Spotlight and search DyoSnap. | DyoSnap is found with the camera icon. |  |
| INS-10 | F | In Finder right click a PNG, choose Open With. Repeat for a JPEG, an MP4 and a MOV. Open the PNG with DyoSnap. | DyoSnap is offered for all four types and is not the default app. The PNG opens in the DyoSnap editor, also when DyoSnap was not running before. |  |
| INS-11 | F | Run /Applications/DyoSnap.app/Contents/MacOS/dyosnap --version and again with -V. | Both print DyoSnap <version> (the version shown under Settings > About) and exit at once, also while DyoSnap runs. No menu bar icon or window appears. |  |
| INS-12 | S | Fresh settings. Start DyoSnap, quit from the menu bar, start it again. Then turn off "Show this window at every start", quit and start again while recording the screen or polling the window list. | The first two starts show the start window with the box ticked. With the box off the start shows only the menu bar icon: no window, not even for one frame. |  |
| INS-13 | S | With DyoSnap running, open DyoSnap.app again from Finder. Then run: open -a DyoSnap <path to a PNG>. | There is still one DyoSnap process (pgrep -x dyosnap gives one line) and one menu bar icon. The PNG opens in the editor. Note whether the second open shows a window. |  |
| INS-15 | S | With an older release set up and permission granted: change one setting. Quit. Replace DyoSnap.app in Applications with the new release. Start it. | Settings are kept. Settings > About shows the new Version. A capture works without a new screen recording prompt (release builds use the same certificate). | older release, official signed zips |
| INS-16 | F | Quit DyoSnap. Move DyoSnap.app to the Trash. Log out and in. If Launch at login was on, check System Settings > General > Login Items. | No DyoSnap process or menu bar icon. No working login item is left. Saved pictures in ~/Pictures/DyoSnap are untouched. | logout |
| INS-19 | F | Run codesign --verify --deep --strict /Applications/DyoSnap.app and codesign -d -r- /Applications/DyoSnap.app. Run Contents/MacOS/ffmpeg -version. List Contents/Resources. | Verify passes. The certificate SHA-1 matches the one in CONTRIBUTING.md (Signing). ffmpeg prints a configuration without --enable-gpl. Resources hold LICENSE, THIRD_PARTY_NOTICES.txt and ffmpeg/build-ffmpeg.sh. |  |
| INS-20 | S | Turn "Show this window at every start" off, quit, start. Without any window open: press ⌘4 and drag (quit and start again), press ⌘3 and record 5 s (start again), choose Settings… and Open Picture… from the menu bar. | Each works although no window was ever shown: the editor opens with the area, the video window opens with the recording, Settings opens alone, the file dialog appears alone and the picture opens in the editor. |  |
| INS-21 | S | With the box off and DyoSnap not running, open a PNG with DyoSnap from Finder. Quit. Repeat with an MP4. | The editor or video window opens with the file. No start window shows. |  |

## PER Permissions and portals

Source: src/platform/macos/permissions.rs, src/app/events.rs (finish_job), src/app/mod.rs (toast_no_screen), src/prefs_view.rs (permission_card), macos/Info.plist

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| PER-01 | S | Fresh install. Press ⌘4. When macOS asks, allow Screen & System Audio Recording for DyoSnap. Quit and reopen DyoSnap. Press ⌘4 and drag an area. | macOS asks once. After the restart the captured picture shows the real window contents, not only the wallpaper. | permission not yet granted |
| PER-02 | S | Turn DyoSnap off under System Settings > Privacy & Security > Screen & System Audio Recording. Restart DyoSnap. Press ⌘4, then ⌘3. | No crash. A toast says Could not read the screen. Allow screen recording in System Settings › Privacy & Security. with a button Open System Settings. The button opens the screen recording page. If macOS delivers a wallpaper only picture instead, record that as a finding. | permission denied |
| PER-03 | F | With the permission still off, press ⌥⌘6 and ⌘2. | No crash and no hang. Record what appears (system prompt, message or nothing) and whether the clipboard changed. A later capture after granting works. | permission denied |
| PER-04 | S | Press ⌘3, open Recording options, choose a microphone under Audio input, click Record. Allow the microphone prompt. Speak, then stop. | The prompt says DyoSnap records your microphone only when you turn on sound for a screen recording. The video has an AAC audio stream (ffprobe) with your voice. | microphone, permission not yet asked |
| PER-05 | F | Deny the microphone under System Settings > Privacy & Security > Microphone. Restart DyoSnap. Record with a microphone selected. | No crash. Either a message starting with Recording stopped is shown, or the video opens with silent sound. Record which. A recording with Do Not Record Audio still works. | microphone, permission denied |
| PER-06 | F | Open Settings > General, section Permissions. Note the two rows. Change a permission in System Settings and come back to the window. Use an Open System Settings button. | Rows Screen Recording and Microphone show Allowed, Not allowed or Not asked yet. The status updates when the window gets focus again. The button opens the matching privacy page. |  |

## TRAY Menu bar and tray icon

Source: src/platform/macos/tray.rs, src/app/events.rs (build_menu, recording_menu), src/app/capture/rec_session.rs, src/platform/macos/open_panel.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| TRAY-01 | S | Start DyoSnap and click the menu bar icon. Do it once with a light and once with a dark wallpaper. | A camera icon that stays readable. Entries in order: Capture Area, Capture Previous Area, Capture Full Screen, Record Video, line, Open Picture…, Open from Clipboard, Open Latest Image, line, Latest Snaps, Saved Snaps Folder, line, Settings…, Quit. Each entry has a symbol. Shortcuts ⌘4, ⌥⌘6, ⌘3, ⌥⌘0, ⌘, and ⌘Q are shown. |  |
| TRAY-02 | S | Click Capture Area in the menu and drag an area. Then Capture Full Screen. Then Capture Previous Area. | Each gives a picture that opens in the editor and is on the clipboard. |  |
| TRAY-03 | S | Click Record Video in the menu. | The record area overlay opens. Esc closes it. |  |
| TRAY-04 | F | With no DyoSnap window open and another app in front, click Open Picture… in the menu and press Esc without clicking into the dialog. Click Open Picture… again and pick a PNG. Close it. Click Open Picture… twice in a row. | Only the system file dialog appears, without the start window behind it. It has the keyboard at once: Esc closes it. The picked picture opens in the editor. A second click brings the same dialog forward. |  |
| TRAY-05 | F | Copy a picture in another app. Click Open from Clipboard. Then copy plain text and click it again. | First: the picture opens in the editor. Second: toast There is no picture on the clipboard. |  |
| TRAY-06 | F | On a fresh profile click Open Latest Image. Then capture, close the editor and click it again. | Fresh: toast No screenshot taken yet. Later: the last screenshot opens, also if it was never saved. |  |
| TRAY-07 | F | On a fresh profile open Latest Snaps. Then save more than 10 pictures and videos and open it again. Click one entry. | Fresh: one greyed entry Nothing saved yet. Later: the 10 newest files from the save folder and the video folder, newest first, shown by file name. The chosen file opens. |  |
| TRAY-08 | F | Delete ~/Pictures/DyoSnap. Click Saved Snaps Folder. | The folder is made again and opens in Finder. |  |
| TRAY-09 | S | Click Settings…. | The Settings window opens in front, also when another app window covers the screen. |  |
| TRAY-10 | S | Click Quit. | Icon gone, no dyosnap process (pgrep -x dyosnap is empty), shortcuts no longer react. |  |
| TRAY-11 | S | Start a recording. Look at the menu bar icon and open the menu. Wait 10 s. | Icon is a red dot with a white ring. The time next to it counts up from 00:00. The menu has only Stop Recording, Pause Recording and Cancel Recording. ⌘3 is not shown as a menu key. If Stop or Pause shortcuts are set they are shown. |  |
| TRAY-12 | S | While recording choose Pause Recording, wait 5 s, open the menu, choose Resume Recording, then Stop Recording. | While paused the time stands still with ❚❚ before it and the entry reads Resume Recording. After Resume it counts on. Stop opens the video window and the camera icon is back. |  |
| TRAY-13 | F | Start a recording and choose Cancel Recording. | Recording ends, no video window, no file, camera icon and full menu are back. |  |
| TRAY-20 | F | With no DyoSnap window click Settings… in the menu bar menu. With only Settings open click Open Latest Image. Close all windows, open Settings the same way again, choose Open Picture… and pick a video. | The editor opens, later the video window. The app keeps running (same pid) and Settings stays usable. |  |

## KEY Global shortcuts

Source: src/settings.rs (default_hotkey, ExtraDir), src/platform/macos/tray.rs (Hotkeys), src/prefs.rs (record_key), src/prefs_view.rs (shortcut_card), src/app/events.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| KEY-01 | S | With another app in front press ⌘4, Esc, ⌘3, Esc. | ⌘4 opens the screenshot overlay, ⌘3 the record overlay. |  |
| KEY-02 | S | Press ⌥⌘6. Press ⌘2 and wait. Press ⌥⌘0. | ⌥⌘6 takes the screen under the mouse. ⌘2 takes it after 5 s. ⌥⌘0 opens the latest picture. |  |
| KEY-04 | S | Settings > Screenshots, Shortcuts: click the keys of Capture window, press ⌃⌥W. Press it in another app. | The row reads Press keys… while recording, then ⌃⌥W. The shortcut starts window capture. It still does after an app restart. |  |
| KEY-06 | F | Record ⌘4 for Record video (Video tab). | Record video gets ⌘4. Capture area on the Screenshots tab becomes Not set. ⌘4 starts a recording. |  |
| KEY-07 | F | Give a DyoSnap action a key that another running app already registered globally. | No crash. Record which app reacts. Other DyoSnap shortcuts keep working. |  |
| KEY-08 | F | Hover a shortcut row and click the × (Clear this shortcut) for Capture area. Press ⌘4 in another app. | The row reads Not set. ⌘4 does nothing in DyoSnap and the menu shows no key for Capture Area. |  |
| KEY-10 | S | Settings > Screenshots, More folders > Add folder, choose a folder Work. Give To Work the shortcut ⌃⌥1. Press it in another app and drag an area. | Work contains Snap YYYY-MM-DD HH-MM-SS.png. The clipboard holds the picture. A notification Saved with the path appears. No editor opens. |  |
| KEY-13 | F | Open the start window or editor and press ⌘,. Then record ⌘, for Capture area and press it in the editor. | First: Settings opens. Second: it starts an area capture and ⌘, no longer opens Settings, and the start window … menu shows no key beside Settings…. |  |

## CAP Screenshots

Source: src/app/capture/mod.rs, src/app/capture/overlay.rs, src/app/capture/select.rs, src/app/capture/look/overlay.rs, src/app/events.rs, src/app/frame.rs, src/app/files.rs, src/platform/macos/capture.rs, src/platform/macos/sck.rs, src/platform/macos/clipboard.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| CAP-01 | S | Default settings. Press ⌘4, drag a rectangle, release. | Picture is taken on release with no button or Enter. The editor opens with it. osascript -e 'clipboard info' lists PNGf. No new file in ~/Pictures/DyoSnap. |  |
| CAP-02 | S | Press ⌘4 and move the mouse without pressing. Take the shot from outside the VM if a screenshot tool would cancel the overlay. | Screen is dimmed. Thin crosshair. Round loupe with magnified pixels and a framed middle pixel. Below it a card with the pixel position and a colour swatch with 6 hex digits without #. Hint at the bottom: Drag to choose the area, Enter: whole screen, Esc: cancel. |  |
| CAP-03 | S | Show a solid colour patch of a known value. Press ⌘4, drag from one corner to the other and note size and colour before release. Check the saved pixels (sips -g pixelWidth -g pixelHeight). | While dragging the card shows width × height in pixels. The saved picture has exactly this size. The hex colour matches the patch (within colour profile tolerance). |  |
| CAP-04 | F | Press ⌘4 and drag to each corner and past the screen edge. Also click once without moving and drag only 1 or 2 pixels. | Loupe and card stay on screen. A drag to the edge includes the last pixel row. A click does nothing. An area under 3 pixels is dropped and the overlay stays open. |  |
| CAP-05 | S | Press ⌘4, start a drag, press Esc. Then press ⌘4 and Esc at once. | Overlay closes, normal arrow cursor, no window opens, clipboard unchanged, no file. |  |
| CAP-06 | F | Press ⌘4, then Enter without dragging. | The whole screen with the mouse is captured. |  |
| CAP-07 | F | Press ⌘4, press ⌘4 again. Then ⌘4 followed by ⌘3, then ⌘4 again. | Same shortcut cancels. ⌘3 switches to the record overlay and ⌘4 back to the screenshot overlay, without a flash of DyoSnap windows. |  |
| CAP-08 | S | Assign ⌃⌥W to Capture window (KEY-04). Press it, hover a window that is partly covered, click. | The window under the mouse is highlighted. The picture holds that whole window with its shadow as macOS makes it. Editor opens, clipboard holds it. |  |
| CAP-09 | F | Start window capture and press Esc. | Nothing is captured, no window opens. |  |
| CAP-11 | S | Press ⌥⌘6. | The whole screen under the mouse, without the mouse pointer. Editor opens, clipboard holds it. Pixel size equals the screen resolution. |  |
| CAP-12 | S | Settings > Screenshots, set Timed capture after to 3 s. Press ⌘2 and open a menu in another app. | After about 3 s the screen is captured with the open menu. |  |
| CAP-13 | F | Set the delay to 10 s. Press ⌘2, wait 2 s, press ⌘2 again. | The timed capture is cancelled. Nothing happens after 10 s. |  |
| CAP-14 | F | Click the start window button Timed Capture (5 s). Also click the tiles Capture Area, Capture Full Screen and Capture Window. | The label shows the set delay. The window closes before each capture and is not in the picture. | start window open |
| CAP-15 | S | Restart DyoSnap. Choose Capture Previous Area in the menu. Drag an area. Change the screen content and choose it again. | The first call works like Capture Area. The second takes the same area at once without overlay, with the new content. |  |
| CAP-16 | F | Capture an area, then a full screen with ⌥⌘6, then Capture Previous Area. | Previous repeats the chosen area, not the full screen. |  |
| CAP-17 | S | Set After screenshot to Save to folder and copy. Press ⌘4 and capture. | File ~/Pictures/DyoSnap/Snap YYYY-MM-DD HH-MM-SS.png exists. Clipboard holds the picture. Notification DyoSnap Saved with the path. No window opens. |  |
| CAP-18 | S | Set After screenshot to Copy to clipboard only. Capture. | Clipboard holds the picture and pastes into TextEdit (rich text). No window, no new file. Open Latest Image shows the picture. |  |
| CAP-19 | F | Open DyoSnap editor mode, turn Autosave screenshots on. Capture. | Editor opens and the file is already in ~/Pictures/DyoSnap. |  |
| CAP-20 | F | Save to folder mode. Set Image file format JPEG and JPEG quality 10, capture. Then 100. | Files end in .jpg (file shows JPEG). Quality 10 is clearly smaller and worse. Clipboard still holds PNG. |  |
| CAP-21 | F | Settings > General, Filename template: %T a/b:c %y. Save two captures in the same second if possible, or set the template to Fixed and capture twice. | Name starts with Screenshot, slash and colon become dashes. With a fixed name the second file is Fixed (2).png and the first is unchanged. |  |
| CAP-22 | F | Turn Shrink Retina snaps on. Capture the full screen on a HiDPI display. | Pixel size is half of the native resolution (the size in points). | HiDPI display |
| CAP-23 | F | Set Copy the image to TIFF, capture, run osascript -e 'clipboard info'. | Clipboard lists TIFF and no PNGf. |  |
| CAP-24 | F | Save to folder mode, Copy the path on. Capture and paste into a plain text field and into an image app. Then Copy the image off and capture. | First: clipboard holds picture and file path. Second: only the path. |  |
| CAP-25 | F | Settings > General, Sound effects on. Capture with ⌘4 and ⌥⌘6. Then off. | Shutter sound while on, silent while off. | audio output |
| CAP-26 | S | Open editor and Settings. Press ⌘4 and capture. Repeat in Copy to clipboard only mode. | All DyoSnap windows close before the screen freezes and are not in the picture. Afterwards only the editor opens (editor mode) or nothing. |  |
| CAP-27 | F | Remove ~/Pictures/DyoSnap. Save to folder mode, capture. | The folder is made again and holds the file. |  |
| CAP-28 | F | Save to folder mode. chmod 500 ~/Pictures/DyoSnap. Capture. Restore with chmod 700. | No crash. No file and no Saved notification. Clipboard still holds the picture. Note whether any error is visible (the code shows none here). |  |
| CAP-29 | F | Add an extra folder. Delete it on disk and use its shortcut. Then replace it by a plain file of the same name and use it again. | First: folder is made again and holds the file. Second: no file, no crash, clipboard holds the picture. Note whether an error Could not create is visible. |  |
| CAP-30 | S | With two screens press ⌘4. Move the mouse between screens. Capture an area on the second screen. Press ⌘4 again and press Enter with the mouse on screen 2. | Both screens freeze. Only the screen with the mouse or area is dimmed, crosshair follows. Picture matches the area on screen 2 at its scale. Enter takes screen 2. | 2 screens |
| CAP-31 | F | Drag an area across two screens with different scale. | Record what is saved. The result is cut to one screen's pixels, size in the card equals the file, no crash. | 2 screens |
| CAP-32 | F | Put a full screen app in front, press ⌘4 and capture. Also cover the menu bar and Dock area. | The overlay is above the full screen app, the menu bar and the Dock, and all of them can be captured. |  |
| CAP-33 | F | Start a recording. Press ⌘4, ⌥⌘6, ⌘2. | Nothing happens, no overlay, the recording goes on. |  |
| CAP-34 | S | Turn Show this window at every start off, assign ⌃⌥W to Capture window, quit and start DyoSnap (no window). Type in TextEdit, press ⌃⌥W, click the TextEdit window. Without clicking the editor press R and drag on the picture. Quit, start, capture again and switch to TextEdit as soon as the editor has the focus. Repeat after a login-item start (SYS-01). | DyoSnap is the active app and the editor is in front of TextEdit. R reaches the editor: the drag draws a rectangle. TextEdit's text is unchanged. After the switch TextEdit stays in front and gets the keys. |  |

## REC Screen recording

Source: src/app/capture/overlay.rs, src/app/capture/look/overlay.rs, src/app/capture/look/panel.rs, src/app/capture/rec_session.rs, src/app/capture/mac/, src/recbar.rs, src/record.rs, src/platform/macos/recording.rs, src/platform/macos/system.rs, src/app/events.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| REC-01 | S | With Capture mouse cursor on, put the mouse on a plain spot, press ⌘3 and move the mouse away. | Screen freezes with a frame of 75 % of the screen, 8 round handles, size pill in pixels at top right, full screen button, panel with a red Record button and a summary like 15 fps · High · No audio. Hint: Drag to move or resize, also onto another screen, Enter: record, Esc: cancel. No mouse pointer is in the frozen picture at the old spot. |  |
| REC-02 | S | In Settings > Video turn Autosave movies on. Press ⌘3, click Record, move windows for 10 s, click the Stop button on the pill. | Recording starts at once. The video window opens. ~/Movies/Snap YYYY-MM-DD HH-MM-SS.mp4 exists. ffprobe shows h264, 15 fps, about 10 s, no audio stream, frame size equal to the size pill. |  |
| REC-03 | F | Autosave movies off. Record and stop. | The video window opens. No new file in ~/Movies until Save. |  |
| REC-04 | S | Press ⌘3. Move the frame by its middle, resize by corner and side handles, draw a new one outside. Record. | Frame follows. Cursor shape shows move or resize. The size pill updates. Resize stops at a small minimum. The video shows exactly the area. |  |
| REC-05 | F | Draw a frame smaller than 16 points. Then press Enter. | The frame is dropped and the hint Drag to choose the area to record appears. Enter records the whole screen. |  |
| REC-06 | F | Draw a small area, short ones (360 x 125 and 360 x 70 points), a tiny one (24 x 24), ones near the bottom edge, also under the hint, and a narrow one over almost the whole height. | The panel is in the area or below, above or beside it, so that all handles stay usable, and it stays on screen. The size pill and the full screen button are on screen and lie over no handle, the panel or the hint. The hint is at the bottom; where it would cover the frame or a handle there, it is at the top, below the menu bar. All 8 handles show. |  |
| REC-07 | S | Press ⌘3, click the full screen button (Record the whole screen). Click it again (Back to the chosen area). Click it once more and record 5 s. | Frame toggles. Recording has no red frame. The pill sits at the bottom right above the Dock. Video size is the screen resolution. |  |
| REC-08 | S | Press ⌘3 and Esc. Press ⌘3, open Recording options, open a value menu, press Esc twice. | Esc closes the overlay with no window and no file. With a menu open the first Esc closes only the menu. |  |
| REC-09 | F | Open Recording options. For Frame rate choose each of 10 and 60 frames per second and record. Restart DyoSnap and open the panel. | ffprobe shows 10 and 60 fps. The choice is remembered and also shown in Settings > Video. |  |
| REC-10 | F | Record the same moving area (wider than 640 px) with Quality High, Medium and Low (half size). | High is the largest file, Medium smaller. Low has half the width and height. |  |
| REC-11 | S | Audio input: choose a microphone. Record speech 10 s. Then Do Not Record Audio and record. | First video has an aac stream with your voice, in sync. Second has no audio stream. The summary shows the device name. | microphone |
| REC-12 | F | Select an external microphone, unplug it, record. | Recording works without sound. No error. The setting still names the device. | removable microphone |
| REC-13 | F | Record with Capture mouse cursor on and off. | Pointer is in the video only when on. The switch keeps its value after a restart. |  |
| REC-14 | F | Record with Capture mouse clicks on and click a few times. Repeat with it off. | Clicks are marked in the video only when on. The switch keeps its value after a restart. |  |
| REC-16 | S | Record a small area in the middle of the screen. Look at the screen while recording, then at the video. | A thin red frame just outside the area. A dark pill below it with red dot, time, Pause, Stop and X. Tooltips Pause recording, Stop recording, Cancel recording. Neither frame nor pill is in the video. |  |
| REC-18 | S | While recording press Pause on the pill, wait 5 s, press Play, record 5 s, stop. | Paused: amber dot and frame, time stands still. The video plays both parts without the pause and length matches the shown time within about 1 s per pause. |  |
| REC-19 | F | Settings > Video, set shortcuts for Pause or resume and Stop recording. Use them while another app is in front. | Pause toggles, Stop ends and opens the video window. Pill tooltips show the keys. |  |
| REC-20 | S | Record and press ⌘3 again. | Recording stops and the video window opens. No second recording starts. |  |
| REC-21 | S | Start a recording and click the X on the pill. Repeat after one pause and resume. | Pill and frame go, no video window, no file in ~/Movies, no leftover ffmpeg process (pgrep ffmpeg empty), no rec-* mp4 left in $TMPDIR/dyosnap. |  |
| REC-22 | F | Drag the pill by its dot or time to another place, also past each screen edge, into the menu bar and onto the Dock, taken near its upper or lower edge. Then click its buttons. | It moves with the pointer and stays where it is released. All of it stays on the screen under the pointer, below the menu bar and above the Dock. A press on a button never drags. |  |
| REC-23 | F | Draw a frame reaching to the bottom of the screen, then nearly the whole height (close under the menu bar), also one touching a side edge, and record each. Look at the screen and at the first and last video frame. | The pill goes below, else above, else to the bottom of the screen, centred on the area. It is always reachable. No red line is in the video. A side of the frame with no room on the screen is not drawn; the other sides show outside the area, also over the Dock and the menu bar. |  |
| REC-24 | F | Record longer than one hour, or check just past 1:00:00. | Time reads 1:00:00, pill grows to fit, video is complete. | over 1 hour |
| REC-25 | S | On two screens press ⌘3, drag the frame to the second screen, record. | Panel follows the frame. Video shows the area of screen 2. A frame left across both screens is moved into the screen that holds most of it. | 2 screens |
| REC-26 | F | Keep the editor and Settings open, press ⌘3, record. | Both close before the screen freezes and are not in the video. After stop only the video window opens. |  |
| REC-27 | F | Set Autosave movies on, make ~/Movies unwritable (chmod 500), record, stop. Restore. | Video window opens with a toast Could not save the video and the reason. Save works after restore. |  |
| REC-28 | F | Start recording, then kill ffmpeg (pkill ffmpeg). | Frame and pill go, camera icon is back, a window shows a message starting with Recording stopped. |  |
| REC-29 | F | On a test copy of the app remove Contents/MacOS/ffmpeg and sign again ad hoc (codesign with identity set to a single hyphen, options --force --deep). No other ffmpeg installed. Grant permission again, press ⌘3, record and stop. | Panel note: Install ffmpeg for frame rate, quality, pause and trimming. Frame rate and Quality are greyed. Audio offers Default microphone. The pill has no Pause. The result is a .mov. | test copy, no Homebrew ffmpeg |
| REC-31 | F | Use a screen whose width in pixels is not a multiple of 4 (for example 1147 x 745 on a 14 inch MacBook Pro = 2294 pixels). Record the full screen, then an area. While recording run: ps -axww -o args and look for avfoundation. | Both videos have straight edges and right colours, no diagonal stripes. ffmpeg runs with -pixel_format uyvy422. On a screen with a width that is a multiple of 4 it runs with nv12. | screen width not a multiple of 4 (in a VM: a virtual display of such a width) |

## SYS System behaviour

Source: src/platform/macos/system.rs, src/main.rs, src/settings.rs, src/platform/mod.rs, src/app/events.rs (Action::Quit), src/app/frame.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| SYS-01 | S | Settings > General, turn Launch at login on. Log out and in with "Show this window at every start" on, then again with it off. | DyoSnap is listed under System Settings > General > Login Items. After login only the menu bar icon appears, no window even for a moment, and ⌘4 works. dyosnap.log says "started at login: no start window" (the login item passes no --background). | logout, app in Applications |
| SYS-02 | F | Turn Launch at login off. Log out and in. | DyoSnap is not started and is gone from Login Items. | logout |
| SYS-03 | F | First save in Save to folder mode on a fresh install. Allow notifications. Then turn them off in System Settings > Notifications and capture again. | macOS asks once. The banner shows DyoSnap with its icon, Saved and the path, also while a DyoSnap window is active. With notifications off the file is still saved. | fresh install |
| SYS-04 | F | Sleep the Mac for a minute, wake it. Use ⌘4, the menu and a recording. | Icon, shortcuts, capture and recording all work without restart. | real hardware or VM suspend |
| SYS-05 | F | While DyoSnap runs, change resolution or scale, then capture and record. | Overlay covers the whole screen, size and result are correct. |  |
| SYS-06 | F | Start a recording, then change the screen resolution or unplug a screen. Stop. | No crash. A video opens or a message starting with Recording stopped or No video was recorded appears. | 2 screens or resolution change |
| SYS-07 | S | Start DyoSnap, do one capture, close all windows, wait 2 minutes. Check Activity Monitor. | CPU is 0 % to 0.5 %. Memory is around 100 MB (README figure for M1 Pro). No ffmpeg or screencapture child process remains. |  |
| SYS-08 | F | Do 20 captures and 5 recordings, close all windows, check memory and $TMPDIR/dyosnap. | Memory falls back to near the start value. No pile of shot, screen or rec files. The folder has mode 700. |  |
| SYS-09 | S | While capturing, recording and editing run lsof -i -a -p $(pgrep -x dyosnap) and the same for ffmpeg. | No network connections or listening ports. |  |
| SYS-10 | F | Capture once, then read ~/Library/Logs/DyoSnap/dyosnap.log. Look for crash.log there. | The log has time stamped lines such as select: overlay shown. No crash.log. |  |
| SYS-11 | F | Append data to dyosnap.log until it is over 1 MB. Quit and start. | The log starts over and is small. |  |
| SYS-12 | F | Change a setting, quit, open ~/Library/Application Support/DyoSnap/settings.json. Then write invalid JSON into it and start. Restore. | The change is in the file and survives a restart. With invalid JSON the app starts with default settings and no crash. |  |
| SYS-13 | F | Start a recording. Run osascript -e 'quit app "DyoSnap"'. | DyoSnap quits. No ffmpeg process stays behind, the screen recording indicator goes. Settings are intact. |  |
| SYS-15 | S | Close the start window with the red button or ⌘W. Then press ⌘4. | The window goes, the app stays in the menu bar and captures. |  |
| SYS-17 | F | Open the start window and press ⌘Q. Repeat with the Settings window in front. | DyoSnap quits each time: the menu bar icon goes and no process is left. |  |

## HOME Home window

Source: src/app/home_view.rs, src/app/home_art.rs, src/app/files.rs, src/app/events.rs, src/app/window.rs, src/settings.rs, src/main.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| HOME-01 | S | Delete ~/Library/Application Support/DyoSnap/settings.json while DyoSnap is not running. Start DyoSnap. | The home window opens. Heading "Capture something", line "Screenshots and screen recordings stay on this Mac. Nothing is uploaded." Four tiles "Capture Area", "Capture Full Screen", "Capture Window", "Record Video". Buttons "Timed Capture (5 s)" and "Open Picture…". A "…" button. Section "Recent" with link "Open folder". |  |
| HOME-02 | F | Fresh settings. Read the keys shown on the home tiles and on the timed button. | Capture Area shows ⌘4, Capture Full Screen ⌥⌘6, Record Video ⌘3, Timed Capture ⌘2. Capture Window shows no key. |  |
| HOME-03 | S | Click the tile "Capture Area" and drag an area. | The home window closes first. After the drag the editor opens with that area. |  |
| HOME-04 | S | Click the tile "Capture Full Screen". | The editor opens with the whole screen. No DyoSnap window is in the picture. |  |
| HOME-05 | S | Click the tile "Capture Window" and pick another app window. | The editor opens with that window. |  |
| HOME-06 | S | Click the tile "Record Video". | The home window closes and the record area with its panel ("Record" button) appears. Press Esc: no window stays open. |  |
| HOME-07 | S | Click "Timed Capture (5 s)". | The home window closes. About 5 s later the whole screen is taken and the editor opens. |  |
| HOME-08 | S | Click "Open Picture…" and choose test.png. | A file dialog opens with png, jpg, jpeg, mp4, mov selectable. The editor opens with test.png and its file name in the top bar. |  |
| HOME-09 | F | Click "…" (tooltip "More"). | Menu rows in this order: Capture Previous Area, separator, Open Picture…, Open from Clipboard, Open Latest Image, Open Saved Snaps Folder, separator, Settings… (⌘,), separator, Quit DyoSnap. Open Latest Image shows ⌥⌘0. |  |
| HOME-10 | F | Take one area screenshot, open the home window, choose "…" then "Capture Previous Area". | The same area is taken again without dragging and opens in the editor. |  |
| HOME-11 | F | Choose "…" then "Settings…". Close it. Then press Cmd+comma in the home window. | The settings window opens both times with the tabs General, Screenshots, Video, About. |  |
| HOME-12 | F | Choose "…" then "Quit DyoSnap". | The window and the menu bar or tray icon disappear. No dyosnap process is left. |  |
| HOME-13 | S | Delete or empty the save folder (~/Pictures/DyoSnap) and the video folder (~/Movies). Open the home window. | Under "Recent" the text "Nothing saved yet." is shown. No thumbnails. |  |
| HOME-14 | S | Copy 4 pictures and 1 MP4 into ~/Pictures/DyoSnap one after the other (use touch so the times differ, MP4 last but one). Open the home window. | Exactly 3 thumbnails, newest first, each with its file name below. A video shows its first frame with a round play mark. |  |
| HOME-15 | S | Click a picture thumbnail. Then close it, open the home window and click a video thumbnail. | The picture opens in the editor. The video opens in the video window. |  |
| HOME-16 | F | Set Settings > Video > Save folder to another folder. Put a newer MP4 there. Put a GIF there and in the save folder too. Open the home window. | The MP4 from the video folder is listed with the pictures, sorted by time. GIF files are never listed. |  |
| HOME-17 | F | Put a text file renamed to broken.png into the save folder. Open the home window. | Its thumbnail box says "No preview". Clicking it shows the message "Could not open the picture: …". |  |
| HOME-18 | F | With the home window open, delete the newest listed file in Finder. Click its thumbnail. Then close the home window and open it again. | The click shows "Could not open the picture: …" (picture) and does not crash. After reopening the thumbnail is gone. |  |
| HOME-19 | F | Click the link "Open folder". Then "…" > "Open Saved Snaps Folder". Also delete the save folder first once. | Finder opens the save folder both times. A missing folder is created. |  |
| HOME-20 | F | Start an area capture and, while the overlay is up, check no home window is visible. Press Esc. | The capture is cancelled. No DyoSnap window comes back. |  |
| HOME-21 | F | Rest the mouse over a thumbnail and right click it. | The thumbnail shows a hover look. No context menu appears (thumbnails have no context actions). |  |
| HOME-22 | S | Fresh settings. Look below Recent. Click the label "Show this window at every start", click the box, then Tab to it and press Space. Close and reopen the window. Check settings.json. Repeat the look in light mode. | A ticked box below the thumbnails, visible without scrolling in the default window. Box and label both toggle it, the keyboard too, with a focus ring. show_start_window in settings.json follows at once and the state is kept. |  |

## EDIT Editor

Source: src/editor.rs, src/doc.rs, src/app/editor_view.rs, src/app/views.rs, src/app/files.rs, src/app/last_edit.rs, src/app/theme.rs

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
| EDIT-10 | F | Double click an existing text, change it, press Enter. Double click again, delete all characters, press Enter. | The text changes in place. After clearing, the text shape is removed. Cmd+Z brings it back. |  |
| EDIT-11 | S | Press C. Drag from an empty spot onto an object, type here, press Enter. | The text stands at the start point. An arrow runs from it to the object. |  |
| EDIT-12 | F | Press C. Click once on an object, type note, press Enter. Then double click the text and change it. | Arrow tip is at the click, text sits up and left of it. Double click edits the text and keeps the arrow. |  |
| EDIT-13 | S | Press N. Click 3 times. | Red circles with white numbers 1, 2, 3. |  |
| EDIT-14 | F | Select marker 2, press Delete, click a new spot. Choose yellow and click again. | The new marker is 4 (highest plus one). The yellow marker has a black number. |  |
| EDIT-15 | S | Press B. Drag tightly around a line of text. Then drag a second area with Shift. | The area turns into soft colour blocks: no letter can be read, also zoomed in. The second area is a square. Changing colour does not change a blur. |  |
| EDIT-16 | S | Click the colour button (tooltip "Colour"). Pick each of Red, Orange, Yellow, Green, Blue, Purple, Pink, White, Grey, Black once and draw a line. | The popover shows 10 swatches with these tooltips and "Custom…". Each line has the chosen colour. The popover closes after a pick. The current swatch has a blue ring. |  |
| EDIT-17 | F | Colour button > "Custom…". Pick a half transparent colour. Draw a rectangle. | A colour picker opens inside the popover. The rectangle has that colour and is see-through. |  |
| EDIT-18 | S | Move the slider "Thickness and text size" to the left end, draw a line, a text and a marker. Move it to the right end and draw them again. | Lines, text and markers are clearly thicker and larger at the right end. |  |
| EDIT-19 | F | Draw a rectangle. While it is selected, pick blue, then drag the thickness slider from the left end to the right end in one slow drag and release. Press Cmd+Z once, then once more. Redo both. Drag the slider twice with a release in between and press Cmd+Z once. Then open Colour > "Custom…", drag once across the colour field, close the popover and press Cmd+Z once. | The selected rectangle turns blue and thicker while dragging. The first Cmd+Z takes back the whole slider drag, the second the colour blue. Of two drags only the second is taken back. One drag in the colour picker is one step too. |  |
| EDIT-20 | F | Choose green and width at the right end. Quit DyoSnap, start it, open a picture and draw. | Colour and width are still green and wide. |  |
| EDIT-21 | S | Draw a rectangle and an arrow. Click the arrow, drag it. Click the rectangle outline and drag it. | A click selects a shape (handles or dashed frame). Dragging moves it. The inside of an empty rectangle is not a hit. |  |
| EDIT-22 | F | Select a shape, press Esc. Select again and click an empty spot. | The selection frame and handles disappear. The shape stays. |  |
| EDIT-23 | F | Drag an end handle of an arrow. Drag a corner handle of a rectangle, then an oval and a blur area with Shift. | The dragged end or corner follows, the opposite one stays. With Shift the box becomes square or circle. Text, pen, highlighter and markers have no handles. |  |
| EDIT-24 | S | Select a shape and press Delete. Select another and press Backspace. | Each selected shape disappears. |  |
| EDIT-25 | S | Draw 3 shapes. Press Cmd+Z 3 times, then Cmd+Shift+Z twice. Then use the round undo and redo buttons. | Shapes vanish and return in order. Buttons are grey when nothing is left to undo or redo. A new shape after undo disables redo. |  |
| EDIT-26 | F | Press N and click 45 times. Press Cmd+Z until the undo button is grey. | Exactly 40 steps can be undone. 5 markers remain. |  |
| EDIT-27 | S | Draw an arrow. Press X, drag a frame around part of the picture, press Enter. | Outside of the frame is dimmed, its size "W × H" is shown. After Enter the picture has that size, the status line shows it, the arrow is in the right place and still movable. |  |
| EDIT-28 | F | Press X, drag a frame, click "Cancel". Drag again, press Esc. Drag again, click "Crop". Press Cmd+Z. | Cancel and Esc remove the frame without change. Crop applies. Undo restores the full picture. |  |
| EDIT-29 | F | Press X. Drag a tiny frame of 2 to 3 pixels. Then drag a frame and, before applying, press the key A. Press X, drag a frame and press the key T; press Esc. Press X, drag a frame and click the Rectangle button in the pill. Then press Enter. | No frame and no dimming remain in any case, the matching pill button is blue. Enter afterwards crops nothing. The picture is not changed. |  |
| EDIT-30 | S | Click "Resize picture" in the pill. Click "50%", then "Resize". | A dialog "Resize picture" with Width, Height (px), switch "Keep proportions" (on), 25%, 50%, 75%, Cancel, Resize. After Resize the status line shows half the size. |  |
| EDIT-31 | F | Open the dialog, type a new Width, press Enter. Turn "Keep proportions" off and type a Height. Open again and press Esc, then Cancel, then click outside. | Height follows Width while the switch is on. With the switch off only one value changes. Enter in a number field applies. Esc, Cancel and a click outside close without change. |  |
| EDIT-32 | F | Draw a shape, resize to 75%, try to select the shape, then press Cmd+Z. | After resizing the shape is part of the picture and cannot be selected. Undo restores size and the movable shape. |  |
| EDIT-33 | F | Press Cmd+plus 3 times, Cmd+minus once, Cmd+0. Zoom in again and click the size "W × H · N%" in the status line. | The percent value rises, falls, and returns to the fit value. A click on the size also fits. The interface itself does not get bigger. |  |
| EDIT-34 | F | Hold Cmd and scroll over the picture (or pinch). Then scroll without Cmd. | Zoom changes around the pointer. A plain scroll moves the zoomed picture. The picture cannot be moved out of view. | mouse wheel or trackpad |
| EDIT-35 | F | Press A, R, L, O, P, H, T, C, N, B, X one by one. Hover each pill button. | The matching button turns blue each time. Tooltips are "Arrow (A)", "Rectangle (R)", "Line (L)", "Oval (O)", "Pen (P)", "Highlighter: Shift draws a straight line (H)", "Text (T)", "Arrow with text: drag onto the object, then type (C)", "Numbered marker: each click places the next number (N)", "Blur (B)", "Crop (X)", "Resize picture". |  |
| EDIT-36 | F | Start a text box and type rotbx. Commit. Click the file name and type abc. | Letters go into the text or the name. The selected tool does not change. |  |
| EDIT-37 | S | Draw an arrow. Wait 1 s. In Preview choose File > New from Clipboard. | The status shows "Updating the clipboard" and then "On the clipboard". The pasted picture contains the arrow, size equals the status line size. |  |
| EDIT-38 | F | After "On the clipboard", copy some text in another app and look at the editor. | Within 1 s the status changes to "Not on the clipboard". The next edit copies the picture again. |  |
| EDIT-39 | S | Draw a shape and press Cmd+C (or click Copy). Paste into another app. | The editor window closes. The clipboard holds the picture with the shape. No file is added to the save folder. |  |
| EDIT-40 | S | Draw a shape, press Cmd+W. Click the menu bar icon and choose "Open Latest Image". | The same picture opens with the same file name. The shape can still be selected, moved and deleted. |  |
| EDIT-41 | F | Crop and add shapes, close with the window close button, quit DyoSnap, start it, choose Open Latest Image. | The cropped picture with movable shapes is back. |  |
| EDIT-42 | F | After editing and closing, take a new screenshot, close it, choose Open Latest Image. | The new screenshot opens. The old edit is gone. |  |
| EDIT-43 | F | Draw a shape and, with the editor open, quit with "…" > "Quit DyoSnap". Start DyoSnap and choose Open Latest Image. | The same picture with the shape is back. The shape can be selected and moved. |  |
| EDIT-44 | F | Draw a shape. Without closing, use "…" > "Open Picture…" and open test.png. Close it and choose Open Latest Image. | test.png opens in the editor without a question. Open Latest Image shows the first picture with its shape, because test.png was not edited. If test.png is edited too, Open Latest Image with test.png open swaps the two. |  |
| EDIT-45 | S | Click the camera button (tooltip "New capture"). | Menu: Capture Area, Capture Previous Area, Capture Full Screen, Capture Window, Timed Capture (5 s), Record Video, separator, Open Picture…, Open from Clipboard, Open Latest Image, with their keys. Choosing Capture Area closes the editor and starts a capture. |  |
| EDIT-46 | F | Click the "…" button on an unsaved screenshot. | Rows: Save As…, Open in Preview, Close (⌘W), separator, Open Picture…, Open Saved Snaps Folder, Settings…, separator, Quit DyoSnap. No "Show in Finder" and no "Copy File Path". |  |
| EDIT-47 | F | Press T, type abc and without pressing Enter press Cmd+S. | The saved file contains the text abc. |  |
| EDIT-48 | S | Draw a shape. Without closing the editor, take a new area screenshot. Close it and choose Open Latest Image. Repeat with After screenshot set to Copy to clipboard only. | The new capture works without a question. Open Latest Image shows the new capture, not the first picture. This is on purpose: a new capture replaces the stored edit. |  |
| EDIT-49 | F | Draw a shape. Without closing the editor, record a short video, close the video window and choose Open Latest Image. | The picture with its shape is back. |  |
| EDIT-50 | F | Draw a shape and, with the editor open, choose Quit in the menu bar menu. Repeat and press ⌘Q in the editor. Start DyoSnap again and choose Open Latest Image. | The picture with its shape is back. DyoSnap quits without a noticeable delay. |  |
| EDIT-51 | S | Open a picture at least 2500 px wide with small text, a headline about 100 px high and a face. Blur tightly around the headline, the face and a small word, then add one area over a whole paragraph and one over most of the picture. Wait for the clipboard, choose File > New from Clipboard in Preview, then press Cmd+S and view both files at 100 %. | No letter, number or face can be made out in any area. Editor, saved file and clipboard look the same. Nothing outside the areas changes. Small areas still look blurred, not like one flat box. |  |
| EDIT-52 | S | Open a picture in the editor. In TextEdit (plain text) copy two lines of text. Back in DyoSnap press T, click the picture, press Cmd+V, then Enter. Copy the text again, because the edit has put the picture on the clipboard. Click the file name, select all, press Cmd+V, press Enter. | Both lines appear in the text box and stay on the picture. The file name field takes the pasted text too. |  |
| EDIT-53 | F | With no text box open, copy text in another app and press Cmd+V in the editor. Then copy a picture in another app and press Cmd+V again. Then press Cmd+C. | Cmd+V does nothing both times: no shape, no new window, same tool, no error. Cmd+C closes the editor and the clipboard holds the edited picture, as before. |  |
| EDIT-54 | F | Press T, click, type abc, press Cmd+A and Cmd+C. With the box still open, paste into another app. Then back in DyoSnap press Cmd+X, Cmd+V and Enter. | The other app gets the text abc, not a picture, and the editor stays open. Cmd+X and Cmd+V take the text out and put it back. After Enter abc is on the picture and the picture is on the clipboard again. |  |

## FILE Open, save and files

Source: src/app/files.rs, src/app/events.rs, src/app/frame.rs, src/settings.rs, src/app/capture/mod.rs, src/platform/*/clipboard.rs, src/platform/macos/open_panel.rs, src/platform/macos/system.rs, src/platform/linux/instance.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| FILE-01 | S | Take a screenshot and click Save (tooltip shows the folder and Cmd+S). | The editor closes. A notification "Saved" with the path appears. ~/Pictures/DyoSnap has "Snap YYYY-MM-DD HH-MM-SS.png". |  |
| FILE-02 | S | Open Picture… with a PNG from outside the save folder, draw, press Cmd+S. | The original file is unchanged. A new file with the same name is in the save folder and contains the drawing. |  |
| FILE-03 | F | Open a PNG that lies in the save folder, draw, press Cmd+S. Count the files. | The same file is overwritten. No new file. |  |
| FILE-04 | F | Put a.png into the save folder and a different a.png into ~/DyoTest. Open the one in ~/DyoTest and press Cmd+S. Repeat once. | New files "a (2).png" and "a (3).png". a.png is unchanged. |  |
| FILE-05 | S | Take a screenshot, click the file name (tooltip "File name"), type report, press Enter, press Cmd+S. | The save folder has report.png. Enter only ends the name field. |  |
| FILE-06 | F | Name a screenshot a/b:c and save. Name another with only spaces and save. | The first file is a-b-c.png. The second gets a "Snap YYYY-MM-DD HH-MM-SS" name. |  |
| FILE-07 | F | Open a saved file from the save folder, change its name in the top bar, save. | A new file with the new name is written. The old file stays (there is no rename of files on disk). |  |
| FILE-08 | S | Click the chip PNG next to the name (tooltip "Click to switch between PNG and JPG"), then save. | The chip says JPG. The file ends in .jpg and file(1) reports JPEG. Settings > Screenshots > Image file format now says JPEG. |  |
| FILE-09 | S | "…" > "Save As…". Change name and folder, save. | A save dialog opens in the save folder with "<name>.png" filled in. The file is written there and the editor closes. |  |
| FILE-10 | F | Save As with a name ending in .jpg while the format is PNG. | The file is a real JPEG (check with file). |  |
| FILE-11 | F | "…" > "Save As…", then cancel the dialog. | No file is written. The editor stays open with all shapes. |  |
| FILE-12 | F | Make a folder read only (chmod 500), set it as save folder, take a screenshot and press Cmd+S. | A message "Could not save: …" shows and the editor stays open. Restore with chmod 700. |  |
| FILE-13 | S | Draw on a screenshot and press Cmd+W. Look at the save folder. | No question is asked. No file is written. Open Latest Image brings the drawing back. |  |
| FILE-14 | F | Save a screenshot, open it from Recent, look at the "…" menu, choose "Show in Finder". | Finder opens the folder with the file selected. |  |
| FILE-15 | F | In the same menu choose "Copy File Path" and paste into a text field. | The message "Copied the file path" shows. The pasted text is the full path of the file. |  |
| FILE-16 | F | "…" > "Open in Preview" on a picture with a shape. | Preview opens a PNG copy that contains the shape. The editor stays open. |  |
| FILE-17 | S | Open Picture… and choose a JPG, then a PNG. | Each opens in the editor with the file stem as name and the picture size in the status line. The status says "Not on the clipboard" until an edit. |  |
| FILE-18 | F | Open Picture… and press Cancel. | Nothing opens and nothing crashes. Without a window before, no window appears. |  |
| FILE-19 | F | Open a text file renamed to x.png. | A message starting "Could not open the picture:" shows. |  |
| FILE-20 | S | Copy a picture in another app. Choose "Open from Clipboard". | The editor opens with that picture, name from the template, status "On the clipboard". |  |
| FILE-21 | F | Copy plain text. Choose "Open from Clipboard". | A message "There is no picture on the clipboard" shows. |  |
| FILE-22 | S | Quit DyoSnap. Delete ~/Library/Application Support/DyoSnap/latest-capture.png, latest-edit.json and latest-edit.png. Start and choose Open Latest Image with an empty save folder. Then put one PNG there and choose it again. | First the message "No screenshot taken yet". Then the newest PNG from the save folder opens. |  |
| FILE-23 | S | In Finder use Open With > DyoSnap on a PNG. Then on an MP4. | The PNG opens in the editor, the MP4 in the video window. Only one DyoSnap runs. |  |
| FILE-24 | F | Quit DyoSnap. Run open -a DyoSnap ~/DyoTest/test.png. | DyoSnap starts and the editor shows test.png. |  |
| FILE-25 | F | Drag test.png from Finder onto the home window, then another picture onto the editor, then an MP4. | Each dropped file opens (picture in editor, MP4 in video window). Dropping two files opens only the first. |  |
| FILE-26 | F | Drop a text file onto the home window. | A message starting "Could not open the picture:" shows. |  |
| FILE-27 | F | Take a screenshot, save it, delete the file in Finder, then Open Latest Image and press Cmd+S. | The picture returns. Save writes a new file again. |  |
| FILE-28 | F | On a Retina screen take an area screenshot, save it, run sips -g pixelWidth -g dpiWidth on the file. Open it again. | The DPI is 144 (72 on a normal screen). Reopened it shows at the same size on screen. | Retina screen or HiDPI VM mode |
| FILE-29 | F | Set Settings > Screenshots > Copy the path on and Copy the image on. Take a screenshot, click Copy, paste into a text field and into an image app. | A file is saved in the save folder. The text field gets its path, the image app gets the picture. |  |
| FILE-30 | F | Copy the image off, Copy the path on. Take a screenshot, click Copy, paste into a text field. | A file is saved. The pasted text is its path. The editor closes. |  |
| FILE-31 | F | Copy the image off and Copy the path off. Take a screenshot and click Copy. | A message "Could not copy the picture" shows and the editor stays open. The status says "Not on the clipboard". |  |

## VID Video window

Source: src/video.rs, src/app/video_view.rs, src/app/files.rs, src/app/events.rs, src/platform/*/recording.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| VID-01 | S | Record an area for about 10 s and stop. | The video window opens, always dark. Top: camera button, file name "Snap YYYY-MM-DD HH-MM-SS", chip MP4, buttons "Save as MP4", "Copy" (blue), "…". Bottom: play button, timeline with 8 small pictures, time "00:00 / 00:10". The first frame is shown. |  |
| VID-02 | S | Open ~/DyoTest/clip.mp4 (10 s with tone). Click play, then pause. Press Space twice. | Picture and time advance, sound is heard. Pause stops both. Space does the same as the button. Tooltips "Play (Space)" and "Pause (Space)". |  |
| VID-03 | F | Let the video play to the end, then press play again. | It stops at the end. The next play starts at the beginning. |  |
| VID-04 | S | Click in the middle of the timeline. Then drag the red playhead. | The frame and the time follow. Dragging does not move the trim handles. |  |
| VID-05 | S | Drag the left handle to 2 s and the right handle to 5 s. | Outside parts are dimmed. The time shows the length of the chosen part "/ 00:03". Play runs only from 2 s to 5 s. |  |
| VID-06 | F | Drag the left handle past the right one. | The handles never cross or overlap. At least 0.2 s stay selected. |  |
| VID-07 | S | Trim to about 3 s and click "Save as MP4". | The button reads "Saving…" and is disabled, then the window closes with notification "Saved". ~/Movies has a new .mp4. ffprobe shows about 3 s. |  |
| VID-08 | S | Record, do not trim, press Cmd+S. | ~/Movies has one new .mp4 with the full length. The window closes. |  |
| VID-09 | S | Record and click "Copy" (or Cmd+C). Paste in Finder. | The video is saved in ~/Movies. The window closes. Paste creates a copy of that file. |  |
| VID-10 | F | Set Settings > Video > Autosave movies on, record, then click Copy. Count files. | One file exists from right after the recording. Copy adds no second file and puts that file on the clipboard. |  |
| VID-11 | S | Set Save as to "QuickTime (.mov)". Record and save. | The button reads "Save as MOV", chip MOV. The file ends in .mov and ffprobe reads it. |  |
| VID-12 | S | Set Save as to "Animated GIF (.gif)". Record 5 s and save. | The button reads "Save as GIF". A .gif file of about 5 s is in the video folder. It animates in a loop and has no sound. |  |
| VID-13 | F | GIF with frame rate 5 fps, GIF size 50%. Save a recording. Run ffprobe. | Frame rate 5 fps, width and height about half of the recording. |  |
| VID-14 | F | GIF quality High, then Low, saving the same clip each time. | The Low file is smaller than the High file. |  |
| VID-15 | F | Open clip.mp4, set Save as MOV, save without trimming. | A .mov with the same length and codec (ffprobe) is written to the video folder without long encoding. |  |
| VID-16 | F | Open a MP4 from ~/DyoTest, do not trim, click "Save as MP4". | No new file is made in the video folder. A notification "Saved" shows and the window closes. |  |
| VID-17 | F | Open a MP4 from ~/DyoTest, trim and save. | A new file with the same name is in the video folder. The original is unchanged. |  |
| VID-18 | S | Record, click the file name, press Cmd+A, type demo, press Enter, save. | The video folder has demo.mp4. Enter only ends the name field. |  |
| VID-19 | F | Autosave movies on. Record. Change the name to demo2 and click Save. | A file demo2.mp4 exists, next to the autosaved one. The window closes with a notification "Saved". |  |
| VID-20 | F | Save the same name twice (two recordings both named demo). | Second file is "demo (2).mp4". |  |
| VID-21 | F | Autosave movies off. Record, then press Cmd+W. Check the video folder and Recent. | The window closes without a question. No file is saved. The recording is not listed. |  |
| VID-22 | F | Click "…" before and after saving (autosave on for the saved state). | Unsaved: Open in QuickTime Player, Close (⌘W), Open Picture…, Open Saved Snaps Folder, Settings…, Quit DyoSnap. Saved: also Show in Finder and Copy File Path. |  |
| VID-23 | F | On a saved video use "Show in Finder", "Copy File Path" and "Open in QuickTime Player". | The file is selected in the file manager. The path is pasted as text. The default player opens the file. |  |
| VID-24 | F | Set the video folder to a read only folder. Record and click Save. | A message "Could not save the video: …" shows. The window stays open. No empty file is left. |  |
| VID-25 | F | Open a text file renamed to bad.mp4. | No crash. The picture area reads "Preview and trimming need ffmpeg (brew install ffmpeg). You can still save the video or open it in QuickTime Player." (also with ffmpeg present, report that wording). The play button is greyed and there is no timeline. |  |
| VID-27 | F | Click the camera button in the video window. | The same new capture menu as in the editor. Choosing Capture Area closes the video and starts a capture. |  |
| VID-28 | F | Resize the video window by dragging an edge and a corner. | The window keeps the shape of the video. It does not get smaller than 772 x 360 and not larger than the screen. |  |
| VID-29 | F | Play a video, then close the window while it plays. | The sound stops at once. |  |
| VID-30 | F | Record a 2 s video and open it. | The timeline shows pictures, play and trim work. |  |
| VID-31 | F | Turn Autosave movies on and record. Click the toast "Saved to …" in the video window. | Hovering it reads "Show in Finder". A click shows the saved file in the file manager. The toast goes by itself after a few seconds. |  |
| VID-32 | F | Open ~/DyoTest/clip.mp4, change the name to copy1 and click "Save as MP4" without trimming. | copy1.mp4 is in the video folder. The original is unchanged. A notification "Saved" shows and the window closes. |  |

## PREF Settings window

Source: src/settings.rs, src/prefs.rs, src/prefs_view.rs, src/app/window.rs, src/app/capture/look/panel.rs, src/app/capture/mod.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| PREF-01 | S | Open Settings (Cmd+comma from the home window). | Window 480 x 640, the title shows the name of the selected tab, tabs General, Screenshots, Video, About. Not resizable, yellow and green buttons grey. Switching tabs keeps size and place. |  |
| PREF-02 | F | Close Settings with Cmd+W, open it, close it with the close button. Press Cmd+comma twice. | Both ways close it. Only one settings window exists. |  |
| PREF-03 | F | Fresh settings. Read every value on General. | Launch at login off, Show start window at launch on, Sound effects off, Appearance System, Filename template "Snap %Y-%m-%d %H-%M-%S", Apply to reopened files off, a Permissions card, "Reset all settings". The whole tab fits without scrolling. |  |
| PREF-04 | F | Turn Launch at login on, reopen Settings, then turn it off. | The switch stays on. DyoSnap is listed in System Settings > General > Login Items. After off it is gone. |  |
| PREF-06 | S | Set Appearance to Light, then Dark, then System. | Settings, home window and editor change at once. Video window and capture overlay stay dark. System follows the desktop look. |  |
| PREF-07 | S | Set Filename template to %T_%Y%m%d_%R_%%. Take a screenshot and save. Record and save. | Files are named like Screenshot_20261224_a1b2c_%.png and Screencast_20261224_x9y8z_%.mp4 (5 random characters). |  |
| PREF-08 | F | Template %y %H%M%S a/b:c %q. Save a screenshot. Then clear the field and save another. | First name has two digit year and time, / and : become -, %q stays as text. With an empty template the name is "Snap YYYY-MM-DD HH-MM-SS". |  |
| PREF-09 | F | Apply to reopened files off: open test.png. Close. Turn it on and open test.png again. | Off: the name is test. On: the name follows the template. |  |
| PREF-10 | S | Change several settings, then click Reset. Check all tabs. | All values are back to defaults at once, without a question. Extra folders are gone. Saved files stay. Launch at login keeps its state. The default shortcuts work again (⌘4, ⌥⌘6, ⌘2, ⌘3, ⌥⌘0). |  |
| PREF-11 | S | Fresh settings. Read every value on Screenshots. | After screenshot "Open DyoSnap editor", Timed capture after 5 s, Image file format PNG, JPEG quality 90%, Save folder ~/Pictures/DyoSnap, More folders "Optional, up to 9", Autosave off, Shrink Retina snaps off, Copy the image on with PNG, Copy the path off, External image editor Preview. |  |
| PREF-14 | F | Move Timed capture after to 1 s, then 30 s. Look at the home button and the Shortcuts list. | The slider stops at 1 and 30. Button and row show "(1 s)" and "(30 s)". The capture waits that long. |  |
| PREF-15 | S | Image file format = JPEG. Take a screenshot and save. | The file ends in .jpg and file reports JPEG. The editor chip says JPG. |  |
| PREF-17 | S | Save folder > "Choose…" and pick ~/DyoTest/shots. Save a screenshot. | A folder dialog opens. The row shows the path with ~. Hover shows the full path. The file lands there and Recent shows it. |  |
| PREF-18 | S | Autosave screenshots on. Take a screenshot and close the editor with Cmd+W. | The file exists in the save folder right after the capture. "…" offers Show in Finder. |  |
| PREF-19 | F | Autosave on. Take a screenshot, draw, press Cmd+S. | The autosaved file is overwritten with the drawing. No second file. |  |
| PREF-20 | F | Shrink Retina snaps on. Take a 400 x 300 point area screenshot and read the size. Repeat with the switch off. | On: about 400 x 300 pixels. Off: about 800 x 600. | scale 200% |
| PREF-21 | F | Copy the image popup = TIFF. Take a screenshot with Copy to clipboard only. Run osascript -e 'clipboard info'. | The clipboard has TIFF data and no PNG. With PNG it has PNG data. |  |
| PREF-22 | F | Turn Copy the image off. Take a screenshot (Copy path off). | The editor opens and the status says "Not on the clipboard". The old clipboard content is unchanged. |  |
| PREF-23 | F | Autosave on, Copy the path on, Copy the image off. Take a screenshot. Paste into a text field. | The text is the path of the saved file. The status says "Path on the clipboard". |  |
| PREF-24 | F | External image editor: open the list. Choose Photos, then use "Open in Photos" in the editor. | The list has Preview, Photos, Choose…. The editor menu row says "Open in Photos" and Photos opens the picture. |  |
| PREF-25 | F | External image editor > "Choose…" and pick an app. Then use the "Open in …" row. Restart and check. | The app dialog starts in /Applications and offers .app files. The row and setting show the app name, also after restart. |  |
| PREF-26 | S | More folders > "Add folder", pick ~/DyoTest/work. | A row with a folder icon, the path and a "Remove this folder" cross appears above. A row "To work" appears under Shortcuts, "Not set". |  |
| PREF-27 | F | Add the save folder as extra folder. Add ~/DyoTest/work a second time. | Nothing is added in both cases. |  |
| PREF-28 | F | Add 9 different folders. | After the ninth the "Add folder" button is disabled. |  |
| PREF-29 | F | With 3 folders give each a shortcut. Remove the middle folder. Add a new one. | The others keep their shortcuts and still save into their folders, and the files of the removed folder stay. The removed shortcut does nothing. The new folder has "Not set". |  |
| PREF-32 | F | Make the extra folder read only and use its shortcut. Restore after. | No file is written. The picture is still on the clipboard. No crash. |  |
| PREF-33 | F | Open Settings > Screenshots and read the Shortcuts defaults. | Capture area ⌘4, Capture previous area Not set, Capture full screen ⌥⌘6, Timed capture (5 s) ⌘2, Capture window Not set, Open latest image ⌥⌘0, Open from clipboard Not set. Hint "Click a shortcut, then press the new keys. Esc cancels." |  |
| PREF-34 | S | Click the keys of Capture area, press Ctrl+Alt+K. | The keycap reads "Press keys…" in blue, then shows ⌃⌥K. The new key starts a capture, ⌘4 does not. Home tile shows ⌃⌥K. |  |
| PREF-35 | F | Start recording a shortcut: press K alone, then Shift+K, then Esc. Start again and press F6. Start again and click the keycap again. | K alone and Shift+K are ignored. Esc keeps the old keys and does not close the window. F6 is accepted without a modifier. A second click cancels. |  |
| PREF-40 | S | Read every value on Video with fresh settings. | Recording frame rate 15 fps, Recording quality High, Save as MPEG-4 (.mp4), no GIF rows, Save folder ~/Movies, Autosave movies off, Record video ⌘3, Pause or resume Not set, Stop recording Not set. |  |
| PREF-41 | S | Recording frame rate 30 fps. Record 5 s and save. Run ffprobe. | ffprobe shows 30 fps. The record panel summary also says 30 fps. Choices are 10, 15, 24, 30, 60. |  |
| PREF-43 | F | Save as = Animated GIF (.gif). | Three rows appear: GIF frame rate 10 fps, GIF quality High, GIF size 100%. |  |
| PREF-44 | F | GIF: set recording rate 60, move GIF frame rate to the maximum. Then set recording rate 10. Then 30 again. | Maximum is 30 fps. With recording rate 10 the slider shows 10. With 30 the old value returns. |  |
| PREF-45 | F | Move GIF size to both ends and GIF quality to Medium. | Size stops at 10% and 100%. Values stay after reopening. |  |
| PREF-46 | S | Video > Save folder > "Choose…" and pick another folder. Record and save. | The file is written to the new folder. |  |
| PREF-47 | S | Autosave movies on. Record 5 s. | The file is in the video folder as soon as the video window opens. The window stays open. |  |
| PREF-50 | F | Choose an Audio input in the record panel, then restart and open the panel. | The panel summary shows the device, also after restart. Choosing "Do Not Record Audio" shows "No audio". | microphone |
| PREF-51 | S | Change one value on each tab, quit DyoSnap, start it, open Settings. | All values are kept. ~/Library/Application Support/DyoSnap/settings.json holds them. |  |
| PREF-52 | F | Quit. Write {"sound": "yes"} (wrong type) into settings.json. Start DyoSnap and open Settings. | DyoSnap starts, all values are defaults and the home window shows (the default). The start does not touch the broken file; the next changed setting overwrites it without a warning or backup. |  |
| PREF-53 | F | Quit. Cut settings.json in the middle. Start DyoSnap. | It starts with defaults and does not crash. |  |
| PREF-54 | F | Quit. In settings.json set "appearance": "Sepia" and keep other changed values. Start. | Appearance shows System. All other values are kept. |  |
| PREF-55 | F | Quit. Replace settings.json with {"welcomed": true, "gif_quality": 60, "video_format": "Gif"}. Start and open Settings > Video. | Old file loads: GIF size is 60% (old key). All other values are defaults. The home window shows at start with its box ticked (the file has no show_start_window). |  |
| PREF-56 | F | Quit. In settings.json add extra_dirs with a relative path, id 0, a double id, a double path and 12 valid entries. Start. | Only valid, unique entries are listed, at most 9. No crash. |  |
| PREF-57 | F | Quit. Set "hotkeys": false in settings.json. Start. | No global shortcut works. Menus and home tiles show no keys. |  |
| PREF-58 | F | Resize the home window, close it, reopen. Then quit, start and open it. | The size stays while DyoSnap runs. After a restart it opens at the default 980 x 620. |  |
| PREF-59 | F | Run Settings on a screen less than 680 points high. | The window is lower than 640, the header stays and the content scrolls. A scroll bar shows while scrolling. | small screen mode |
| PREF-61 | S | Fresh settings. Open the home window and Settings > General side by side. Turn "Show start window at launch" off, then tick the home box "Show this window at every start" again, then untick it. Turn the switch on and off with the home window closed. Last, with the box off, quit and start, open Settings from the menu bar, turn the switch on, then quit and start. | Switch and box always show the same state, at once, and settings.json (show_start_window) follows. Turning the switch on opens no window at once; the next start shows the home window with its box ticked. |  |

## ABOUT About

Source: src/prefs_view.rs, src/about.rs, src/main.rs

| ID | Level | Steps | Expected | Needs |
|---|---|---|---|---|
| ABOUT-01 | S | Settings > About. | App icon, "DyoSnap", "Version 2.0.0" (or the version under test), the text "A lightweight, free and open-source app for screenshots and screen recordings. Nothing is ever uploaded.", buttons Website, Check for Updates, Report a Problem, the copyright line "© <year> <holder> · GPL-3.0-or-later" (holder as in README.md), "Provided as is, without warranty.", link Third-Party Licenses. |  |
| ABOUT-02 | F | Click Website, Check for Updates, Report a Problem. | The default browser opens https://github.com/pschu13r/dyosnap, then /releases, then /issues. |  |
| ABOUT-03 | F | Click Third-Party Licenses. | A local THIRD_PARTY_NOTICES.txt opens in a text app. It names ffmpeg. |  |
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
| LOOK-09 | F | macOS: drag the top bar of home and editor. Double click a free part of it. | The window moves. Double click does what System Settings sets (zoom or minimize). |  |
| LOOK-10 | F | macOS: make the editor full screen, close it with ⌘W, take a new screenshot. | The window returns to a normal size. Window buttons sit in the middle of the top bar. |  |
| LOOK-12 | S | Switch the screen between a HiDPI and a normal mode. Open home, editor, video window, Settings. | Text and icons are sharp, nothing is cut off, a screenshot shows at the size it had on screen. | two display modes |
| LOOK-14 | F | Move the editor to a second screen, take a screenshot on each screen. | The window opens centred on the screen where the capture was made. | 2 screens |
| LOOK-15 | F | Close the editor, take a screenshot again. Then close the editor and open a picture. | The window has a size made for the new picture, not the old one. It is on screen and focused. |  |
| LOOK-16 | F | Open the editor and press Tab repeatedly. Press Space or Enter on the focused button. Then click with the mouse. | A focus ring moves through undo, redo, camera, name, chip, size, Save, Copy, "…" and the pill. The key press acts like a click. The ring goes away after a mouse click. |  |
| LOOK-17 | F | Tab to the thickness slider and use the arrow keys. | The width changes by one step per press. The focus stays on the slider. |  |
| LOOK-18 | F | Use only Tab, Enter and Esc on the home window, including the "…" menu. | Every tile and button gets a ring in order and can be activated. The page scrolls to the focused item. |  |
| LOOK-19 | F | In Settings use Tab, arrow keys on a slider, Enter on a popup, arrows and Enter in its list, Esc. | All controls are reachable. The popup list is usable by keyboard and Esc closes only the list. |  |
| LOOK-20 | F | Save a screenshot with a 150 character name. Open the home window and open the file. | The name is cut with "…" in the thumbnail and in the editor top bar. Buttons are not pushed out. |  |
| LOOK-21 | F | Use a file name of 300 characters and save. | A message "Could not save: …" shows and the editor stays open. No crash. |  |
| LOOK-22 | F | Set a very long folder path as save folder and add a folder with a very long name. | Paths and the "To …" row are cut with "…". Hover shows the full path. Switches and buttons stay in place. |  |
| LOOK-23 | F | Open a picture named with umlauts, emoji and spaces. Draw text with umlauts and save. | The name shows (emoji may be a box, report it). The saved text shows the umlauts. |  |

