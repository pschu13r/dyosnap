#!/bin/bash
# Fixed end-to-end cases for Linux, run in the test VM:
#
#   DYOSNAP_BIN=<path in the VM> e2e/linux/run.sh <gnome|kde> SELECTOR...
#
# SELECTOR        case ID (CAP-01), section (CAP) or level (S, F), from the checklist
# DYOSNAP_BIN     the build under test, a path inside the VM (required, ~/ is the VM home)
# DYOSNAP_VM      Lima VM name (default lightsnap); it must be running
# E2E_OUT         folder on this machine for screenshots and logs (default e2e/out)
# E2E_CHECKLIST   default e2e/checklist-linux.md
#
# Prints one line per case (pass, fail, look, not scripted), then the overview sheets of the
# "look" cases. Exit code: 0 no failure, 1 a case failed, other: the run itself broke.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
usage() { sed -n '2,12p' "$0" >&2; exit 2; }
[ $# -ge 2 ] || usage
desktop=$1
shift
case $desktop in gnome | kde) ;; *) usage ;; esac
if [ -z "${DYOSNAP_BIN:-}" ]; then
  echo "DYOSNAP_BIN is not set: name the build under test (path inside the VM)" >&2
  exit 2
fi
vm=${DYOSNAP_VM:-lightsnap}
out=${E2E_OUT:-$here/../out}
checklist=${E2E_CHECKLIST:-$here/../checklist-linux.md}

ids=$(python3 "$here/../checklist.py" "$checklist" "$@") || exit 2

status=$(limactl list --format '{{.Name}} {{.Status}}' | awk -v n="$vm" '$1 == n { print $2 }')
if [ "$status" != Running ]; then
  echo "VM $vm is ${status:-missing}. Start it first: limactl start --tty=false $vm (stop it when done)" >&2
  exit 3
fi
in_vm() { limactl shell --workdir / "$vm" -- "$@"; }

mkdir -p "$out"
# shellcheck disable=SC2016  # $HOME is the one in the VM
COPYFILE_DISABLE=1 tar --no-xattrs --exclude=__pycache__ -C "$here" -cf - guest session kde-input |
  in_vm bash -c 'rm -rf "$HOME/dyosnap-e2e/scripts" && mkdir -p "$HOME/dyosnap-e2e/scripts" && tar -C "$HOME/dyosnap-e2e/scripts" -xf -'

rc=0
# shellcheck disable=SC2016,SC2086  # $HOME is the one in the VM; the IDs are single words
in_vm bash -lc 'exec python3 "$HOME/dyosnap-e2e/scripts/guest/main.py" "$@"' e2e "$desktop" "$DYOSNAP_BIN" $ids || rc=$?

# Only the pictures of the cases of this run are replaced.
for id in $ids; do
  rm -f "$out/$id-$desktop-"*.png
done
rm -f "$out/sheet-$desktop-"*.png "$out/look-$desktop.txt" "$out/run-$desktop.log"
# shellcheck disable=SC2016  # $HOME is the one in the VM
in_vm bash -c '[ ! -d "$HOME/dyosnap-e2e/out" ] || tar -C "$HOME/dyosnap-e2e/out" -cf - .' |
  tar -C "$out" -xf - || echo "could not copy the results back" >&2

# Overview sheets, 4 pictures each, of the cases that somebody has to look at.
pictures=()
if [ -f "$out/look-$desktop.txt" ]; then
  while IFS= read -r name; do
    [ -f "$out/$name" ] && pictures+=("$out/$name")
  done <"$out/look-$desktop.txt"
fi
n=1
i=0
while [ $i -lt ${#pictures[@]} ]; do
  sheet=$(printf '%s/sheet-%s-%02d.png' "$out" "$desktop" "$n")
  if "$here/../sheet.sh" "$sheet" "${pictures[@]:$i:4}" >/dev/null; then
    echo "sheet: $sheet"
  else
    echo "sheet failed: $sheet" >&2
    rc=1
  fi
  i=$((i + 4))
  n=$((n + 1))
done
echo "log: $out/run-$desktop.log"
exit $rc
