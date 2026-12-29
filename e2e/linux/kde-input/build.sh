#!/bin/bash
# Builds kfake and keis into the folder given as $1 (in the VM). Skipped if up to date.
# Needs gcc, wayland-scanner, libwayland-dev, libei-dev, plasma-wayland-protocols.
set -e
src=$(cd "$(dirname "$0")" && pwd)
out=${1:?usage: build.sh <folder>}
mkdir -p "$out"
cp "$src/kcursor.py" "$out/"
stamp=$(cat "$src"/*.c | md5sum | cut -c1-32)
[ -x "$out/kfake" ] && [ -x "$out/keis" ] && [ "$(cat "$out/stamp" 2>/dev/null)" = "$stamp" ] && exit 0
xml=/usr/share/plasma-wayland-protocols/fake-input.xml
wayland-scanner client-header "$xml" "$out/fake-input-client.h"
wayland-scanner private-code "$xml" "$out/fake-input-protocol.c"
# shellcheck disable=SC2046  # the pkg-config flags have to be split
gcc -O2 -Wall -I"$out" -o "$out/kfake" "$src/kfake.c" "$out/fake-input-protocol.c" $(pkg-config --cflags --libs wayland-client)
# shellcheck disable=SC2046  # the pkg-config flags have to be split
gcc -O2 -Wall -o "$out/keis" "$src/keis.c" $(pkg-config --cflags --libs libei-1.0)
echo "$stamp" >"$out/stamp"
