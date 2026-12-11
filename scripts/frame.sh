#!/usr/bin/env bash
# The standing frame scenario: one long visit in the windowed client, drawing what the client draws
# today, which reports what the frame budgets (D-CBCY4M2MH23FPM7A) are judged on.
# `frame.sh [ticks [content set [client arguments...]]]`. Each slice that draws something adds it here at the count play
# has, and meets its share here. It reports, under the run's stamp, the GPU time of the frames (all
# their work, uploads included, as the budget has it) and their CPU time, each also by system, the
# client's memory at each block's freeze and its wall-time marks. frames.sh holds the gates. Another
# set, such as figures-shown and figures-off, which rounds of one build interleave to judge what
# the debug text's figures cost, is the same run on other content, whose digest its client's log names.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
ticks=${1:-$frames_standing_ticks}
set=${2:-base}
shift $(($# < 2 ? $# : 2))
frames_run frame "$set" "$ticks" synced "$@"
