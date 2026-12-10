#!/usr/bin/env bash
# The standing frame scenario: one long visit in the windowed client, drawing what the client draws
# today, which reports what the frame budgets (D-CBCY4M2MH23FPM7A) are judged on.
# `frame.sh [ticks [content set]]`. Each slice that draws something adds it here at the count play
# has, and meets its share here. It reports, under the run's stamp, the GPU time of the frames (all
# their work, uploads included, as the budget has it) and their CPU time, each also by system, the
# client's memory at each block's freeze and its wall-time marks. frames.sh holds the gates. A set
# other than base, such as figures-shown and figures-hidden, which rounds of one build interleave to
# judge what the debug text's figures cost, names the run after it.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
set_name=${2:-base}
name=frame
[ "$set_name" = base ] || name=frame-$set_name
frames_run "$name" "$set_name" "${1:-$frames_standing_ticks}" synced
