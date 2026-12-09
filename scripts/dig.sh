#!/usr/bin/env bash
# The frame scenario while the player builds, `dig.sh [ticks]`: the standing visit of frame.sh, in
# which the client plays its player's part and breaks and places blocks as fast as a player clicks.
# Every build that changes the world is a chunk meshed and lit again and uploaded, so the run shows
# whether the frame budgets (D-CBCY4M2MH23FPM7A) hold while the world is edited; the server's log
# says how many builds it applied, and its tick's work with them.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
# Server ticks between the breaks and between the placings: some eight builds a second.
break_every=6
place_every=10
frames_run dig base "${1:-$frames_standing_ticks}" synced --break-every "$break_every" --place-every "$place_every"
grep -E '^builds: ' "$frames_client_log"
