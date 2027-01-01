# DyoSnap

A light screenshot and screen-recording app that saves you unnecessary clicks, for the macOS menu bar and Linux desktops.
Nothing is uploaded: captures are saved locally, and screenshots are copied to the clipboard.

**[Download the latest release](https://github.com/pschu13r/dyosnap/releases/latest)**
for macOS (Apple Silicon) and Linux (Wayland, x86_64 and arm64).

<img width="960" alt="DyoSnap demo: take a screenshot, add an arrow and paste it into a ticket, then record the screen and paste the video" src="docs/hero.webp" />

## Features

- **Fewer clicks:** every screenshot goes to the clipboard right away, and every edit
  updates it. No extra copy step after you annotate.
- **Small, sharp videos:** you choose the frame rate and quality. Text stays readable,
  and the files are small enough to send right away, with no detour through HandBrake.
  Built-in recorders make huge files.
- **Pixel-exact:** while you pick an area, a crosshair and a loupe show the pixels under
  the mouse, with the size and the colour. Let go and the picture is taken.
- **Extra folders:** add up to 9 more save folders in Settings and
  give each its own shortcut. Press it, pick an area, and the picture lands in that folder.
- **Fast and light:** while it waits in the menu bar, it uses 0% CPU and about 100 MB of
  memory (M1 Pro, macOS 27). The download is about 8 MB on macOS, about 18 MB installed,
  ffmpeg included.
- **Free and open source. No account, no cloud, no ads, no subscription.** DyoSnap makes no network
  connections. Your captures stay on your computer.

## Install

The start window shows at every start except at login; you can turn it off there ("Show
this window at every start") or in Settings › General ("Show start window at launch").
On Linux without a tray icon it always opens.

### macOS

Needs Apple Silicon and macOS 27 or later.

1. Download `DyoSnap-<version>.zip` from
   [Releases](https://github.com/pschu13r/dyosnap/releases), unzip it and move
   `DyoSnap.app` to **Applications**.
2. Open it. The app is not notarized by Apple (that needs a paid developer account), so
   macOS blocks the first start. See the steps below.
3. Allow **Screen & System Audio Recording** when DyoSnap asks, then quit and reopen it.

<details>
<summary>macOS blocks the app on first start</summary>

1. macOS says it cannot check the app. Click **Done** (not "Move to Trash").
2. Go to **System Settings › Privacy & Security**, scroll down to the message about DyoSnap
   and click **Open Anyway**. Confirm with your password or Touch ID.

Instead of these steps, you can remove the download mark in Terminal:

```bash
xattr -dr com.apple.quarantine /Applications/DyoSnap.app
```

</details>

To check that your copy was built by Philipp Schuler, see
[Signing](CONTRIBUTING.md#signing-macos) in CONTRIBUTING.md.

### Linux

Wayland only (no X11). Tested on GNOME and KDE Plasma.

Add the DyoSnap repository (signed with its own key) and install from there. Updates then
arrive with your normal system updates.

```bash
# Ubuntu, Debian
sudo curl -fsSL https://dyosnap.github.io/dyosnap-archive-keyring.asc -o /usr/share/keyrings/dyosnap-archive-keyring.asc
sudo curl -fsSL https://dyosnap.github.io/dyosnap.sources -o /etc/apt/sources.list.d/dyosnap.sources
sudo apt update && sudo apt install dyosnap

# Fedora
sudo dnf config-manager addrepo --from-repofile=https://dyosnap.github.io/dyosnap.repo
sudo dnf install dyosnap
```

That's all. **The packages bring ffmpeg and everything else DyoSnap needs, so there is
nothing to install by hand.** Optional on Fedora: for smaller videos, switch to the ffmpeg
from RPM Fusion (see [Dependencies](docs/linux.md#dependencies)).

For packages without the repository, first start and differences to macOS, see
[docs/linux.md](docs/linux.md).

Linux downloads of releases after 2.0.0 can be checked to come from this repository's
pipeline with `gh attestation verify <file> --repo pschu13r/dyosnap`. The macOS zip is
built locally and not covered.

## Docs

- [docs/linux.md](docs/linux.md): install options, dependencies and desktop differences on Linux
- [docs/recording.md](docs/recording.md): how recording works
- [docs/architecture.svg](docs/architecture.svg): component diagram
- [CONTRIBUTING.md](CONTRIBUTING.md): build from source, signing, contributing

## Why DyoSnap

I am a product owner and take what feels like a million screenshots and recordings a day.
I wanted fewer clicks and small videos. When my last tool started to leak several GB of
memory, I built my own.

The name (formerly LightSnap) comes from the Greek δύο (*dyo*, "two"): screenshots and recordings.

## License

Copyright (C) 2026 Philipp Schuler

DyoSnap is free software: you can redistribute it and/or modify it under the terms of the
GNU General Public License as published by the Free Software Foundation, either version 3
of the License, or (at your option) any later version. It is distributed without any
warranty. See [LICENSE](LICENSE). Releases up to 2.1.0 were published under the MIT
license and stay under it.

The app ships ffmpeg (LGPL 2.1+) and the code of many Rust crates, see
[THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt).

DyoSnap is a free, non-commercial hobby project, provided as is without warranty or support. Recording other
people's screens, calls or voices may require their consent.
