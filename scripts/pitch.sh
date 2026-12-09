#!/bin/sh
# Pitch evidence, not a gameplay or budget scenario: three headless players join in turn, so that they take the
# seats content/sets/pitch.jsonnet frames, and hold pitches up, level and down; a windowed client, the fourth
# player, flies the set's viewpoints and shoots their dolls bending to the pitch the server carries.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"

mkdir -p "$run_dir"
cd "$here"
guard=180
content=$(content_dir pitch)
server_start "$run_dir/pitch-server.log" "$guard" pitch 4

# pitch_player <name> <turns>: a headless player holding a pitch of <turns> above level, who has joined once
# this returns. It asks for more ticks than the shots take, and is stopped when the script exits.
pitch_players=""
pitch_player() {
    pitch_log=$run_dir/pitch-$1.log
    pitch_folder=$(player_folder "$pitch_log")
    rm -rf -- "$pitch_folder"
    timeout "$guard" "$(client_binary linux)" --content "$content" --player "$pitch_folder" --ticks 4500 \
        --pitch "$2" "$address" > "$pitch_log" 2>&1 &
    pitch_players="$pitch_players $!"
    stop_on_exit "$!"
    for _ in $(seq 200); do
        ! grep -q '^joined: ' "$pitch_log" || return 0
        sleep 0.1
    done
    echo "player $1 did not join:" >&2
    cat "$pitch_log" >&2
    exit 1
}
pitch_player up 0.2
pitch_player level 0
pitch_player down -0.2

frames_shoot pitch "$guard" --content "$content" --ticks 300 "$address" \
    || { echo "the watching client failed:" >&2; cat "$frames_client_log" >&2; exit 1; }
frames_held
grep '^shot: viewpoint ' "$frames_client_log"
# The pitched players held their pitches to the last shot.
for pid in $pitch_players; do
    kill -0 "$pid" 2> /dev/null || { echo "a pitched player left before the shots were taken" >&2; exit 1; }
done
echo "pitch: shots in $frames_viewpoints"
