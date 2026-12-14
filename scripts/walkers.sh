#!/usr/bin/env bash
# Gait evidence, not a gameplay or budget scenario: six headless players join in turn, so that they take the
# seats content/sets/walkers.content.ts frames on a flat roof, and once each stands there it holds the keys of one way
# of moving: it stands, steps sideways, walks, backs away, jumps where it stands or runs, each that goes
# somewhere turning as it goes, so that it goes round in its viewpoint. A windowed client, the seventh player,
# flies the set's viewpoints and shoots their dolls as the server moves them.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"

display_needed walkers
mkdir -p "$run_dir"
cd "$here"
guard=180
content=$(content_dir walkers)
server_start "$run_dir/walkers-server.log" "$guard" walkers 7

# walker <name> [client arguments...]: the next seat's player, logging to walkers-<name>.log.
walker() {
    frames_seat "$run_dir/walkers-$1.log" "$guard" "$content" "${@:2}"
}
# A walk is 0.3 of the way, about the doll's walk gait's 1.5 m/s of the 5 m/s the keys make all the way.
walk=0.3
walker idle
walker strafe --hold right,turn-left --pace "$walk"
walker walk --hold forward,turn-left --pace "$walk"
# Turning right, so that one backing away goes round on the side one going forward does.
walker back --hold back,turn-right --pace "$walk"
# Where it stands: a jumping player's way in the air is not held to a circle.
walker jump --hold jump
walker run --hold forward,turn-left

frames_shoot walkers "$guard" --content "$content" --ticks 300 "$address" \
    || { echo "the watching client failed:" >&2; cat "$frames_client_log" >&2; exit 1; }
harness frames held "$frames_client_log"
grep '^shot: viewpoint ' "$frames_client_log"
# The walkers kept walking to the last shot.
frames_seats_held
echo "walkers: shots in $frames_viewpoints"
