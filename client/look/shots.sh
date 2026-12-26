#!/usr/bin/env bash
# Shoots the look study's pictures of a house of blocks (task/roof-shape, never merged), in software:
#   shots.sh <run folder> <content set> <walls> <ask file>...
# One client on the levelled yard, with MORK_LOOK_WALLS=<walls>, which draws what the ask files say, one after the
# other, and quits. An ask file holds the lines of MORK_LOOK_LAB (client/src/look.h): parts, figures, wait, shot.
# MORK_LOOK_ROOF_HOLES and the like are passed on. shots.txt holds the cameras of the trial. Needs `mise run build` first.
set -euo pipefail
here=$(cd "$(dirname "$0")/../.." && pwd)
mkdir -p "$1"
run=$(cd "$1" && pwd) set=$2 walls=$3
shift 3
rm -f "$run/ask" "$run/done" "$run"/*client.log
first=$(sed -n 's/^parts //p' "$1" | head -1) figures=$(sed -n 's/^figures //p' "$1" | head -1)
(
    cd "$here"
    # Which of the terrain's shaders there are is settled as the client starts: with `facets` or without.
    MORK_LOOK=$first MORK_LOOK_GENTLE=yard MORK_LOOK_WALLS=$walls MORK_LOOK_LAB=$run MORK_SOFTWARE_RENDER=1 \
        MORK_LOOK_FIGURES=$figures MORK_RUN_DIR=$run \
        exec timeout 1500 mise run harness run frame 100000 "$set"
) > "$run/log" 2>&1 &
client=$!
trap 'kill "$client" 2> /dev/null || true' EXIT
for ask in "$@"; do
    while read -r _ shot _; do mkdir -p "$(dirname "$shot")" && rm -f "$shot"; done < <(grep '^shot ' "$ask")
    cp "$ask" "$run/next"
    mv "$run/next" "$run/ask"
    while [ ! -e "$run/done" ] && kill -0 "$client" 2> /dev/null; do sleep 0.3; done
    rm -f "$run/done"
done
echo quit > "$run/ask"
# The client ends early on purpose, so the run's status says nothing: the shots and the log do.
wait "$client" || true
trap - EXIT
failed=0
if grep -hE '^(look: (cannot|no )|terrain: )|ERROR: ' "$run"/*client.log >&2; then failed=1; fi
for ask in "$@"; do
    while read -r _ shot _; do [ -s "$shot" ] || { echo "shots: no $shot" >&2 && failed=1; }; done < <(grep '^shot ' "$ask")
done
[ "$failed" = 0 ] || echo "shots: see $run/log" >&2
exit "$failed"
