#!/usr/bin/env bash
# Pitch evidence, not a gameplay or budget scenario: three headless players join in turn, so that they take the
# seats content/sets/pitch.jsonnet frames, and hold pitches up, level and down; a windowed client, the fourth
# player, flies the set's viewpoints and shoots their dolls bending to the pitch the server carries.
set -euo pipefail
shopt -s inherit_errexit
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
    player_join "$run_dir/pitch-$1.log" "$guard" "$content" --ticks 4500 --pitch "$2"
    pitch_players="$pitch_players $player_pid"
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
