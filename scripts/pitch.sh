#!/usr/bin/env bash
# Pitch evidence, not a gameplay or budget scenario: three headless players join in turn, so that they take the
# seats content/sets/pitch.content.ts frames, and hold pitches up, level and down; a windowed client, the fourth
# player, flies the set's viewpoints and shoots their dolls bending to the pitch the server carries.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"

display_needed pitch
mkdir -p "$run_dir"
cd "$here"
guard=180
content=$(content_dir pitch)
server_start "$run_dir/pitch-server.log" "$guard" pitch 4

frames_seat "$run_dir/pitch-up.log" "$guard" "$content" --pitch 0.2
frames_seat "$run_dir/pitch-level.log" "$guard" "$content" --pitch 0
frames_seat "$run_dir/pitch-down.log" "$guard" "$content" --pitch -0.2

frames_shoot pitch "$guard" --content "$content" --ticks 300 "$address" \
    || { echo "the watching client failed:" >&2; cat "$frames_client_log" >&2; exit 1; }
harness frames held "$frames_client_log"
grep '^shot: viewpoint ' "$frames_client_log"
# The pitched players held their pitches to the last shot.
frames_seats_held
echo "pitch: shots in $frames_viewpoints"
