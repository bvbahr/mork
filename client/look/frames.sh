#!/usr/bin/env bash
# The faceted look study's frames: `frames.sh [warm|cold|all] [day|night|cave|all] [<folder>]`, `all` where
# nothing is named, as <folder>/<palette>-<scene>-<viewpoint>.png. `frames.sh warm aa` shoots two viewpoints
# with the edges left as they are, smoothed by a pass and drawn at 4 samples, as
# <folder>/aa-<none|smooth|msaa>-<viewpoint>.png.
#
# Needs `mise run build` first. Each scene is one client, drawn in software, which stays up and shoots both
# palettes (MORK_LOOK_LAB, client/src/look.c): it draws only the frames it saves, once the world has come
# and rested. Never more than two clients run at once. The figures are read from MORK_LOOK_STORE's
# figures-facet.bin and, in the cave, figures-facet-cave.bin; MORK_LOOK_TUNE is passed on.
#
# One palette by a plain run of the harness, whose shots land in <its folder>/look-day-viewpoints:
#   MORK_LOOK=facets,tufts,torch-facing,shadow,sky,haze,bloom,tone,actor,trees,warm-worn \
#     MORK_LOOK_GENTLE=1 MORK_LOOK_FIGURES=<bin> MORK_SOFTWARE_RENDER=1 MORK_RUN_DIR=<its folder> \
#     mise run harness run look-day
# (in the cave without MORK_LOOK_GENTLE). It draws every frame, so it takes minutes where this takes one,
# may shoot before the far ground has come, and ends in 1 for want of a `timing gpu-actors` line.
set -euo pipefail
here=$(cd "$(dirname "$0")/../.." && pwd)
store=${MORK_LOOK_STORE:-/scratch/$USER/mork/look-study}
palettes=${1:-all} scenes=${2:-all} out=${3:-$store/frames}
[ "$palettes" = all ] && palettes="warm cold"
[ "$scenes" = all ] && scenes="day night cave"
[ "$scenes" = aa ] && scenes="aa-pass aa-msaa"
mkdir -p "$out"
out=$(cd "$out" && pwd)

# What a client is asked for: the viewpoints of content/sets/look-study.ts, the eye and what it looks at.
ask_for() {
    local palette=$1 scene=$2 part=warm-worn figures=$store/figures-facet.bin
    [ "$palette" = cold ] && part=cold-bleak
    [ "$palette" = smooth ] && part=warm-worn,smooth-edges
    [ "$palette" = msaa ] && part=warm-worn,msaa
    [ "$scene" = cave ] && figures=$store/figures-facet-cave.bin
    [ "$palette" = halfway ] && MORK_LOOK_TUNE=$(cat "$store/halfway.tune")
    echo "parts facets,tufts,torch-facing,shadow,sky,haze,bloom,tone,actor,trees,$part"
    echo "figures $figures"
    [ -n "${MORK_LOOK_TUNE:-}" ] && echo "tune $MORK_LOOK_TUNE"
    echo "wait 1500"
    if [ "$scene" = cave ]; then
        echo "shot $out/$palette-cave-cave.png 145.4 -18.6 121.6 154 -19 124"
        echo "shot $out/$palette-cave-wall.png 150 -18.2 129 156 -18.4 118"
        return
    fi
    if [ "${scene#aa-}" != "$scene" ]; then
        # The far hills keep some of the detail the last view asked for, so each view is shot after the other.
        echo "shot $out/aa-$palette-slope.png 44 -4 200 70 -7.5 178"
        echo "shot $out/aa-$palette-far.png 30 9 209 85 -8 145"
        echo "shot $out/aa-$palette-slope.png 44 -4 200 70 -7.5 178"
        return
    fi
    echo "shot $out/$palette-$scene-ground.png 47.6 -6.8 195.8 52.6 -8 185"
    echo "shot $out/$palette-$scene-actor.png 50.6 -6.9 193.3 52 -8 188.6"
    echo "shot $out/$palette-$scene-slope.png 44 -4 200 70 -7.5 178"
    echo "shot $out/$palette-$scene-far.png 30 9 209 85 -8 145"
    echo "shot $out/$palette-$scene-wild.png 28 8 214 110 -34 150"
}

shoot() {
    local scene=$1 run=$store/runs/frames-$1 set=look-$1 look=facets client palette shot failed=0
    # The samples are set when the client starts, so `msaa` has one of its own.
    case "$scene" in
        aa-pass) local palettes="none smooth" set=look-day ;;
        aa-msaa) local palettes=msaa set=look-day look=facets,msaa ;;
    esac
    mkdir -p "$run"
    rm -f "$run/ask" "$run/done"
    (
        cd "$here"
        if [ "$scene" != cave ]; then export MORK_LOOK_GENTLE=1; fi
        MORK_LOOK=$look MORK_LOOK_LAB=$run MORK_LOOK_FIGURES=$store/figures-facet.bin MORK_SOFTWARE_RENDER=1 \
            MORK_RUN_DIR=$run exec timeout 900 mise run harness run frame 100000 "$set"
    ) > "$run/log" 2>&1 &
    client=$!
    for palette in $palettes; do
        ask_for "$palette" "$scene" > "$run/next"
        while read -r _ shot _; do rm -f "$shot"; done < <(grep '^shot ' "$run/next")
        mv "$run/next" "$run/ask"
        while [ ! -e "$run/done" ] && kill -0 "$client" 2> /dev/null; do sleep 0.3; done
        rm -f "$run/done"
    done
    echo quit > "$run/ask"
    # The client ends early on purpose, so the run's status says nothing: the shots and the log do.
    wait "$client" || true
    for palette in $palettes; do
        while read -r _ shot _; do
            [ -s "$shot" ] || { echo "frames: no $shot" >&2 && failed=1; }
        done < <(ask_for "$palette" "$scene" | grep '^shot ')
    done
    if grep -hE '^(look: (cannot|no )|terrain: )|ERROR: ' "$run"/*client.log >&2; then failed=1; fi
    [ "$failed" = 0 ] && echo "frames: $scene: done" || echo "frames: $scene: see $run/log" >&2
    return "$failed"
}

failed=0 pids=()
for scene in $scenes; do
    if [ "${#pids[@]}" = 2 ]; then
        wait "${pids[0]}" || failed=1
        pids=("${pids[1]}")
    fi
    shoot "$scene" &
    pids+=("$!")
done
for pid in "${pids[@]}"; do wait "$pid" || failed=1; done
exit "$failed"
