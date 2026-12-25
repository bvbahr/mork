#!/usr/bin/env bash
# Plays the look study in the real window, on the display of one's own shell: `play.sh <what> [warm|cold]`, after
# `mise run build`. <what> is
#   hills      the calmer hills, to walk, dig and build on; the default
#   ground     the ground trial's stage: facets as the ground's own shape, with its cave, tunnel and dug pit
#   rural, utility, military, cars, gear, arms, rural-night
#              the look's models, stood on a clearing to the left of where one starts; nobody bumps into them.
#              Each is a file scenes/<what>.bin, which figures.mjs wrote as its stage `yard:<what>`.
#   rural-blocks, rural-night-blocks, utility-blocks
#              the farmhouse or the garage as real blocks to break and build on, its models on them. The blocks have
#              their finish; with MORK_LOOK_PLAIN=1 they are drawn plain.
#   rural-roof-steps, rural-roof-slants
#              the farmhouse with its roof of slate blocks in steps or slanted, bare of the model's roof.
# The server is this script's own, on a port of the loopback, and ends with the window. Its world and the player are
# kept from one time to the next in the build's folder, one for each <what>.
set -euo pipefail
cd "$(dirname "$0")/../.."
# Asked of mise each time: a shell that came from another checkout may hold that one's.
out=$(mise exec -- sh -c 'echo "$MORK_OUT"')
what=${1:-hills} palette=${2:-warm}
kept=$out/look-play/$what
mkdir -p "$kept"
set=look-day
export MORK_LOOK=facets,tufts,torch-facing,shadow,sky,haze,bloom,tone
case "$palette" in
    warm) MORK_LOOK+=,warm-worn ;;
    cold) MORK_LOOK+=,cold-bleak ;;
    *) echo "play: warm or cold, not $palette" >&2 && exit 2 ;;
esac
case "$what" in
    hills) export MORK_LOOK_GENTLE=1 ;;
    ground) export MORK_LOOK_FIELD=rough ;;
    *)
        scene=$what
        case "$what" in
            rural-roof-steps|rural-roof-slants) scene=rural-roof ;;
            rural-night-roof-steps|rural-night-roof-slants) scene=rural-night-roof ;;
        esac
        export MORK_LOOK_GENTLE=yard MORK_LOOK_FIGURES=$PWD/client/look/scenes/$scene.bin
        MORK_LOOK+=,actor,trees
        [ -s "$MORK_LOOK_FIGURES" ] || { echo "play: no $MORK_LOOK_FIGURES" >&2 && exit 2; }
        [[ $what != *-night* ]] || set=look-night
        case "$what" in
            rural*-blocks) export MORK_LOOK_WALLS=farmhouse ;;
            rural*-roof-steps) export MORK_LOOK_WALLS=farmhouse-steps ;;
            rural*-roof-slants) export MORK_LOOK_WALLS=farmhouse-slants ;;
            utility*-blocks) export MORK_LOOK_WALLS=garage ;;
        esac
        ;;
esac
"$out/cargo/release/mork-server" --content "$out/content/$set" --data "$kept/world" --listen 127.0.0.1:0 \
    > "$kept/server.log" 2>&1 &
server=$!
trap 'kill "$server" 2> /dev/null || true' EXIT
for _ in $(seq 100); do
    grep -q '^listening ' "$kept/server.log" && break
    kill -0 "$server" 2> /dev/null || { cat "$kept/server.log" >&2 && exit 1; }
    sleep 0.1
done
address=$(sed -n 's/^listening \([^ ]*\).*/\1/p' "$kept/server.log")
key=$(sed -n 's/^key //p' "$kept/server.log")
"$out/linux/client-window" --assets "$out/assets" --content "$out/content/$set" --player "$kept/player" \
    --trust-key "$key" "$address"
