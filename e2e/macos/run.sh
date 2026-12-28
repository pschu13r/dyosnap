#!/bin/bash
# Fixed end-to-end cases for macOS, run on the host against a macOS test VM:
#
#   e2e/macos/run.sh SELECTOR...
#
# SELECTOR        case ID (CAP-01), section (CAP) or level (S, F), from the checklist
# DYOSNAP_VM      Lima VM name (default dyosnap-macos-scripts); it must be running
# DYOSNAP_APP     the build under test, a DyoSnap.app on this machine (default dist/DyoSnap.app);
#                 it is copied into the VM
# E2E_OUT         folder on this machine for screenshots and logs (default e2e/out)
# E2E_CHECKLIST   default e2e/checklist-macos.md
#
# Prints one line per case (pass, fail, look, not scripted), then the overview sheets of the
# "look" cases. Exit code: 0 no failure, 1 a case failed, other: the run itself broke.
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
usage() { sed -n '2,15p' "$0" >&2; exit 2; }
[ $# -ge 1 ] || usage
vm=${DYOSNAP_VM:-dyosnap-macos-scripts}
app=${DYOSNAP_APP:-$here/../../dist/DyoSnap.app}
out=${E2E_OUT:-$here/../out}
checklist=${E2E_CHECKLIST:-$here/../checklist-macos.md}

ids=$(python3 "$here/../checklist.py" "$checklist" "$@") || exit 2

status=$(limactl list --format '{{.Name}} {{.Status}}' 2>/dev/null | awk -v n="$vm" '$1 == n { print $2 }')
if [ "$status" != Running ]; then
  echo "VM $vm is ${status:-missing}. Start it first: limactl start --tty=false $vm (stop it when done)" >&2
  exit 3
fi

mkdir -p "$out"
# Only the pictures of the cases of this run are replaced.
for id in $ids; do
  rm -f "${out:?}/$id-macos.png" "${out:?}/$id-macos-"*
done
rm -f "${out:?}/sheet-macos-"*.png "${out:?}/look-macos.txt" "${out:?}/run-macos.log"

rc=0
# shellcheck disable=SC2086  # the IDs are single words
python3 "$here/main.py" "$vm" "$app" "$out" $ids || rc=$?

# Overview sheets, 4 pictures each, of the cases that somebody has to look at.
pictures=()
if [ -f "$out/look-macos.txt" ]; then
  while IFS= read -r name; do
    [ -f "$out/$name" ] && pictures+=("$out/$name")
  done <"$out/look-macos.txt"
fi
n=1
i=0
while [ $i -lt ${#pictures[@]} ]; do
  sheet=$(printf '%s/sheet-macos-%02d.png' "$out" "$n")
  if "$here/../sheet.sh" "$sheet" "${pictures[@]:$i:4}" >/dev/null; then
    echo "sheet: $sheet"
  else
    echo "sheet failed: $sheet" >&2
    rc=1
  fi
  i=$((i + 4))
  n=$((n + 1))
done
[ ! -f "$out/run-macos.log" ] || echo "log: $out/run-macos.log"
exit $rc
