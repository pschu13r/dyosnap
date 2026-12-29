#!/bin/bash
# Overview of up to 4 screenshots, 2 per row, in the given order: sheet.sh out.png a.png b.png ...
set -euo pipefail
out=$1; shift
{ [ $# -ge 1 ] && [ $# -le 4 ]; } || { echo "1 to 4 pictures" >&2; exit 1; }
args=(); f=""; l=""; i=0
pos=(0_0 960_0 0_600 960_600)
for p in "$@"; do
  args+=(-i "$p")
  f+="[$i:v]scale=950:590:force_original_aspect_ratio=decrease,pad=960:600:0:0:white,setsar=1[v$i];"
  l+="[v$i]"; i=$((i + 1))
done
if [ $i -eq 1 ]; then f="${f%;}"; map="[v0]"; else
  layout=$(IFS='|'; echo "${pos[*]:0:i}"); f+="${l}xstack=inputs=$i:layout=$layout:fill=white[o]"; map="[o]"; fi
ffmpeg -v error -y "${args[@]}" -filter_complex "$f" -map "$map" -frames:v 1 -update 1 "$out"
i=1; for p in "$@"; do echo "$i: $(basename "$p")"; i=$((i + 1)); done
