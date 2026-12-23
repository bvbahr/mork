#!/usr/bin/env bash
# The faceted look study's frames: `frames.sh [warm|cold|all] [day|night|cave|all] [<folder>]`, both `all`
# unless named, as <folder>/<palette>-<scene>-<viewpoint>.png.
#
# Needs `mise run build` first. Each scene is a run of the harness, drawn in software; the two palettes of
# a scene run side by side, and never more than two at once. The figures are read from
# MORK_LOOK_STORE's figures-facet.bin and, in the cave, figures-facet-cave.bin; MORK_LOOK_TUNE is passed on.
set -euo pipefail
here=$(cd "$(dirname "$0")/../.." && pwd)
store=${MORK_LOOK_STORE:-/scratch/$USER/mork/look-study}
palettes=${1:-all} scenes=${2:-all} out=${3:-$store/frames}
[ "$palettes" = all ] && palettes="warm cold"
[ "$scenes" = all ] && scenes="day night cave"
mkdir -p "$out"

shoot() {
    local palette=$1 scene=$2 part=warm-worn figures=$store/figures-facet.bin gentle=1 run
    run=$store/runs/$palette-$scene
    [ "$palette" = cold ] && part=cold-bleak
    if [ "$scene" = cave ]; then
        figures=$store/figures-facet-cave.bin gentle=
    fi
    mkdir -p "$run"
    local parts=facets,tufts,torch-facing,shadow,sky,haze,bloom,tone,actor,trees,$part status=0
    (
        cd "$here"
        if [ -n "$gentle" ]; then export MORK_LOOK_GENTLE=1; fi
        MORK_LOOK=$parts MORK_LOOK_FIGURES=$figures MORK_SOFTWARE_RENDER=1 MORK_RUN_DIR=$run \
            timeout 420 mise run harness run "look-$scene"
    ) > "$run/log" 2>&1 || status=$?
    if [ "$status" != 0 ]; then
        echo "frames: $palette $scene: the run failed ($status), see $run/log" >&2
        return "$status"
    fi
    for shot in "$run/look-$scene-viewpoints"/*.png; do
        cp "$shot" "$out/$palette-$scene-$(basename "$shot")"
    done
    echo "frames: $palette $scene: done"
}

failed=0
for scene in $scenes; do
    pids=()
    for palette in $palettes; do
        shoot "$palette" "$scene" &
        pids+=("$!")
    done
    for pid in "${pids[@]}"; do
        wait "$pid" || failed=1
    done
done
exit "$failed"
