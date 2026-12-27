#!/usr/bin/env bash
# The damage marks' trial (client/src/plants_trial.h), never merged: serves a place of the new ground by day or
# by night with the flashlight in hand, and flies a list of shots there in software:
#   plants-trial.sh <wood|crags> <day|night> <shots.txt> <meshes.bin|-> <folder for the pictures>
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

[ $# -eq 5 ] || { echo "usage: plants-trial.sh <wood|crags> <day|night> <shots> <meshes|-> <folder>" >&2; exit 2; }
place=$1 hour=$2 shots=$3 meshes=$4 pictures=$5
run=${MORK_TRIAL_RUN:?a scratch folder for the run}/$place-$hour${TRIAL_X:-}
case $hour in
    day) set_name=trial-new-ground-wood ;;
    night) set_name=trial-new-ground-wood-night-lit ;;
    *) echo "plants-trial: day or night" >&2; exit 2 ;;
esac
# The flashlight reaches 20 m about its carrier, so a night's place is where the plants stand.
case $place in
    wood) spawn_x=${TRIAL_X:--1249} spawn_z=${TRIAL_Z:-3155} centre=${TRIAL_CENTRE:-'[-79,1,197]'} ;;
    crags) spawn_x=${TRIAL_X:--3584} spawn_z=${TRIAL_Z:--8704} centre=${TRIAL_CENTRE:-'[-224,4,-544]'} ;;
    *) echo "plants-trial: wood or crags" >&2; exit 2 ;;
esac
rm -rf -- "$run"
mkdir -p "$run/world" "$run/player" "$run/cache" "$pictures"
cp -R "$(content_dir "$set_name")" "$run/content"
jq --argjson x "$spawn_x" --argjson z "$spawn_z" '.players.spawn_x = $x | .players.spawn_z = $z' \
    "$(content_dir "$set_name")/server.json" > "$run/content/server.json"
jq --argjson c "$centre" '.visit.centre = $c | .visit.timeout_ms = 300000' \
    "$(content_dir "$set_name")/client.json" > "$run/content/client.json"
# A viewpoint that is measured would end the visit by itself.
for file in client.json view.json; do
    jq 'del(.. | .measure?)' "$run/content/$file" > "$run/$file" && mv "$run/$file" "$run/content/$file"
done

"$(server_binary linux)" --content "$run/content" --data "$run/world" --listen 127.0.0.1:0 > "$run/server.log" 2>&1 &
server=$!
stop_on_exit "$server"
address=""
for _ in $(seq 300); do
    address=$(sed -n 's/^listening \([^ ]*\).*/\1/p' "$run/server.log")
    [ -z "$address" ] || break
    sleep 0.1
done
[ -n "$address" ] || { cat "$run/server.log" >&2; exit 1; }
key=$(sed -n 's/^key //p' "$run/server.log")

Xvfb -displayfd 3 -screen 0 1280x720x24 -nolisten tcp 3> "$run/display" 2> "$run/xvfb.log" &
xvfb=$!
stop_on_exit "$xvfb"
for _ in $(seq 100); do
    [ ! -s "$run/display" ] || break
    sleep 0.1
done

[ "$meshes" = - ] || export MORK_TRIAL_MESHES=$meshes
status=0
DISPLAY=:$(cat "$run/display") MORK_TRIAL_SHOTS=$shots timeout "${MORK_TRIAL_TIMEOUT:-1500}" \
    "$(variant_dir linux)/client-window" --assets "$assets_dir" --content "$run/content" \
    --player "$run/player" --cache "$run/cache" --ticks 20 --shot "$run/window.png" --viewpoint-shots "$pictures" --trust-key "$key" "$address" \
    > "$run/client.log" 2>&1 || status=$?
grep '^trial:' "$run/client.log" || true
[ "$status" -eq 0 ] || { tail -30 "$run/client.log" >&2; exit "$status"; }
