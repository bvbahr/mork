#!/usr/bin/env bash
# Plays the look study in the real window, on the display of one's own shell, after `mise run build`.
#
# THE MAP WALK: a world whose ground comes from the map's squares, to walk its roads, cuts and tunnels.
#   play.sh map [<where>] [walk|drive] [warm|cold]       the chosen spacing of places
#   play.sh map-wide [<where>] [walk|drive] [warm|cold]  places farther apart
#   play.sh map list                                     what each <where> shows, and starts nothing
# <where>: start (the default), town, village, farm, crossroads, tunnel, cut, asphalt, gravel, dirt, mountains,
#   crags, gullies, hills. Each puts one on the road before the thing, looking at it.
# drive: 15 m/s on foot, to try the distances at a car's speed; walk is the game's own 5 m/s.
# Keys: WASD walk, the mouse looks, space jumps, Escape frees the mouse. To fly: F12 opens the developer tools,
#   then F flies (space up, C down) and N flies through things; Escape closes them. No zombies.
# Roads: asphalt is near black, gravel pale, dirt red-brown. Buildings are stand-ins; there are no caves or
# overhangs. Every run starts anew at the spot.
#
# THE STUDY'S OTHER STAGES: `play.sh <what> [warm|cold]`, where <what> is
#   hills      the calmer hills, to walk, dig and build on; the default
#   ground     the ground trial's stage: facets as the ground's own shape, with its cave, tunnel and dug pit
#   rural, utility, military, cars, gear, arms, rural-night
#              the look's models, stood on a clearing to the left of where one starts; nobody bumps into them.
#              Each is a file scenes/<what>.bin, which figures.mjs wrote as its stage `yard:<what>`.
# Their world and player are kept from one time to the next in the build's folder, one for each <what>.
#
# The server is this script's own, on a port of the loopback, and ends with the window.
set -euo pipefail
cd "$(dirname "$0")/../.."
what=${1:-hills}
[ $# -eq 0 ] || shift
where=start speed=walk palette=warm
for arg in "$@"; do
    case "$arg" in
        warm | cold) palette=$arg ;;
        walk | drive) speed=$arg ;;
        *)
            case "$what" in
                map | map-wide) where=$arg ;;
                *) echo "play: warm or cold, not $arg" >&2 && exit 2 ;;
            esac
            ;;
    esac
done
spots=client/look/map-spots.txt
[ "$what" != map-wide ] || spots=client/look/map-spots-wide.txt
spot_line() { awk -F '\t' -v name="$1" '$1 == name' "$spots"; }
case "$what" in
    map | map-wide)
        if [ "$where" = list ]; then
            awk -F '\t' '!/^#/ { printf "%-11s %s\n", $1, $5 }' "$spots"
            exit 0
        fi
        line=$(spot_line "$where")
        [ -n "$line" ] || { echo "play: no spot $where; see play.sh $what list" >&2 && exit 2; }
        IFS=$'\t' read -r _ x z heading sees <<< "$line"
        echo "$where: $sees"
        ;;
esac
# Asked of mise each time: a shell that came from another checkout may hold that one's.
out=$(mise exec -- sh -c 'echo "$MORK_OUT"')
kept=$out/look-play/$what
set=look-day
export MORK_LOOK=facets,tufts,torch-facing,shadow,sky,haze,bloom,tone
case "$palette" in
    warm) MORK_LOOK+=,warm-worn ;;
    cold) MORK_LOOK+=,cold-bleak ;;
esac
case "$what" in
    map | map-wide)
        export MORK_LOOK_MAP=chosen MORK_LOOK_AT="$x,$z,$heading"
        [ "$what" = map ] || MORK_LOOK_MAP=wide
        set=look-map
        [ "$speed" = walk ] || set=look-map-drive
        # A player kept from another run would be put back where it left, not at the spot.
        rm -rf "${kept:?}/world" "${kept:?}/player"
        ;;
    hills) export MORK_LOOK_GENTLE=1 ;;
    ground) export MORK_LOOK_FIELD=rough ;;
    *)
        export MORK_LOOK_GENTLE=yard MORK_LOOK_FIGURES=$PWD/client/look/scenes/$what.bin
        MORK_LOOK+=,actor,trees
        [ -s "$MORK_LOOK_FIGURES" ] || { echo "play: no $MORK_LOOK_FIGURES" >&2 && exit 2; }
        [ "${what%-night}" = "$what" ] || set=look-night
        ;;
esac
mkdir -p "$kept"
"$out/cargo/release/mork-server" --content "$out/content/$set" --data "$kept/world" --listen 127.0.0.1:0 \
    > "$kept/server.log" 2>&1 &
server=$!
trap 'kill "$server" 2> /dev/null || true' EXIT
for _ in $(seq 300); do
    grep -q '^listening ' "$kept/server.log" && break
    kill -0 "$server" 2> /dev/null || { cat "$kept/server.log" >&2 && exit 1; }
    sleep 0.1
done
address=$(sed -n 's/^listening \([^ ]*\).*/\1/p' "$kept/server.log")
key=$(sed -n 's/^key //p' "$kept/server.log")
"$out/linux/client-window" --assets "$out/assets" --content "$out/content/$set" --player "$kept/player" \
    --trust-key "$key" "$address"
