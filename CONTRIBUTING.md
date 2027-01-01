# Contributing to DyoSnap

Thanks for helping. DyoSnap is a small hobby project, so please read this first.

## What fits

DyoSnap does two jobs, screenshots and recordings, and stays small. Changes that keep
it that way are welcome: bug fixes, better captures and recordings, editor tools, Linux desktop support, docs.

These will not be merged:

- Anything that makes taking a screenshot or recording more complicated, such as extra
  steps, clicks or dialogs. The goal of DyoSnap is to get both done in as few clicks as possible.
- Network access of any kind: uploads, accounts, telemetry, update checks, crash reports.
- Large new dependencies for small features.
- X11 support. DyoSnap on Linux is Wayland only.
- Code under a license that is not compatible with GPL-3.0-or-later.
- GPL parts in the macOS ffmpeg build (such as x264); it stays LGPL.

## Issues

- **Bug:** say what you did, what happened and what you expected. Add your OS version,
  desktop (on Linux) and DyoSnap version (Settings › About). Screenshots help.
- **Idea:** describe the problem first, then your solution.
- **Before a larger change**, open an issue so we can agree on the approach. That saves
  you work on a pull request that cannot be merged.

## Pull requests

1. Fork the repo and create a branch from `main`.
2. Build and run it as described in [Build from source](#build-from-source).
3. Keep the change focused: one fix or feature per pull request.
4. Run `scripts/check.sh` (rustfmt, clippy, tests, ShellCheck, notices) and try your change in
   the running app.
   To run it before every push, turn on the hook once: `git config core.hooksPath .githooks`.
5. Describe what you changed and how you tested it. For UI changes, add a screenshot.

`main` is protected. All changes go through a pull request.

### Rules for code

- **YAGNI:** Build only what the current task needs. No speculative abstractions, options,
  extension points or "might need later" code.
- **KISS:** Prefer the simplest solution that fully solves the problem. Fewer layers, fewer
  moving parts, plain code over clever code.
- **DDD (domain-driven design):** Domain rules (document, capture, recording, settings) live in
  domain code, not in UI or platform code. One name per concept, and types that rule out invalid
  states. No extra layers or patterns for their own sake: YAGNI and KISS win over DDD.
- Linux code lives in `src/platform/linux/` behind `cfg(target_os = "linux")`. Keep
  platform code out of shared modules.
- New crates must use a license listed in [about.toml](about.toml). `scripts/notices.sh`
  fails otherwise.
- No local paths (like `/Users/<name>/...` or `/home/<name>/...`) in code, scripts or docs.
  `scripts/bundle.sh` checks the macOS build for them.
- Do not commit build output (`target/`, `dist/`, `build/`).
- Check the dependencies (licenses, known security issues, sources) with `cargo deny check`.

## Build from source

### macOS

Needs Rust (https://rustup.rs) and the Xcode command line tools. `bundle.sh` also needs
cargo-about: `cargo install --locked --features cli cargo-about`.

```bash
./scripts/build-ffmpeg.sh  # once: build the ffmpeg that ships with the app (a few minutes)
cargo run                  # run from source
./scripts/bundle.sh        # build dist/DyoSnap.app and dist/DyoSnap-<version>.zip
```

Video recording, trimming and GIF export use ffmpeg. `scripts/build-ffmpeg.sh` downloads the
official source, checks its signature and builds an LGPL-only ffmpeg (no x264) that encodes
with Apple's hardware encoder. `bundle.sh` puts it into the app. When run from source,
DyoSnap uses this build, or else an ffmpeg from Homebrew.

### Linux

Ubuntu/Debian package names:

```bash
sudo apt install build-essential pkg-config clang libclang-dev libpipewire-0.3-dev \
  libspa-0.2-dev libwayland-dev libxkbcommon-dev libdbus-1-dev ffmpeg
cargo run                      # run from source
./scripts/bundle-linux.sh      # build the .tar.gz, .deb and .rpm in dist/
```

`bundle-linux.sh` also needs `dpkg-dev` and
`cargo install --locked cargo-deb cargo-generate-rpm` plus cargo-about (see
[macOS](#macos)).

The GitHub workflow `.github/workflows/linux.yml` builds the packages for x86_64 and arm64.

## Architecture

DyoSnap is one Rust app with one UI on both systems: egui/eframe, drawn with OpenGL.
Only `src/platform/` has its own code for macOS and for Linux (tray, shortcuts, screenshots,
clipboard, recording). Video work runs in an ffmpeg child process.

![DyoSnap component diagram (C4 level 3)](docs/architecture.svg)

`scripts/architecture-diagram.py` draws this diagram. Update it when the module layout changes.

[docs/recording.md](docs/recording.md) shows step by step how a recording runs on macOS
and on Linux, and why it works that way.

## Signing (macOS)

Releases by Philipp Schuler are signed with a self-signed certificate:

    DyoSnap, SHA-1 9ed20208d1169d7e53a6053ee6361a894720f1bd

To check a copy, run `codesign -d -r- DyoSnap.app`. It shows the SHA-1 as
`certificate leaf = H"…"`.

`scripts/bundle.sh` signs the app with a certificate called **DyoSnap** if it is in
your keychain. Without it the app is signed ad hoc. That works too, but macOS then treats
every new build as a new app and asks for the screen-recording permission again.

The signature pins the exact certificate. macOS keeps the screen-recording permission only
as long as every build is signed with the same one. A new certificate, or a lost one, makes
every user grant the permission again. So give it a long life and keep a backup.

To create the certificate once (free, no Apple developer account):

1. Open **Keychain Access** (Spotlight: "Keychain Access", or `open -a "Keychain Access"`).
2. Menu **Keychain Access › Certificate Assistant › Create a Certificate…**
3. Name: `DyoSnap`, Identity Type: **Self-Signed Root**, Certificate Type: **Code Signing**.
   Tick **Let me override defaults**, then **Continue**.
4. Validity Period: `7300` days (20 years). Click **Continue** on the following pages and keep
   the defaults. Leave the email address empty, it would show in every signed app.
5. Keychain: **login**. Click **Create**.

The first build after that asks whether `codesign` may use the key: choose **Always Allow**.
To use a different certificate, set `DYOSNAP_SIGN_ID="<name>"`. `bundle.sh` warns 90 days
before the certificate expires and stops if two certificates have the same name.

**Backup:** In Keychain Access, under **My Certificates**, right-click **DyoSnap ›
Export**, save as `.p12` with a strong password, and keep the file and password in a password
manager. To restore it on another Mac, double-click the file.

## License

DyoSnap is under the [GNU GPL, version 3 or later](LICENSE) (GPL-3.0-or-later). By sending a pull request, you agree that
your contribution is published under the same license.

The app ships ffmpeg (LGPL 2.1+) and the code of many Rust crates. Their licenses, the
ffmpeg source and its build options are listed in
[THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt). `scripts/notices.sh` writes that file from
`Cargo.lock` and the ffmpeg build; `bundle.sh` runs it and copies it, `LICENSE` and the ffmpeg
build script into `DyoSnap.app/Contents/Resources/`.

On Linux, ffmpeg is not shipped. `scripts/bundle-linux.sh` writes the crate licenses for the
Linux build into the package as `THIRD_PARTY_NOTICES.txt`.

## No promises

This is a free-time project. Reviews may take a while, and not every pull request will be
merged. That is not a judgment of your work.
