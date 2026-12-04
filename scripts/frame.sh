#!/bin/sh
# The standing frame scenario: one long visit in the windowed client, drawing what the client draws
# today, which reports what the frame budgets (D-CBCY4M2MH23FPM7A) are judged on. `frame.sh [ticks]`.
# Each slice that draws something adds it here at the count play has, and meets its share here. It
# reports, under the run's stamp, the GPU time of the frames (their passes and uploads together, as
# the budget has it) and their CPU time, each also by system, the client's memory at each block's
# freeze and its wall-time marks. frames.sh holds the gates.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
# Enough frames at any refresh rate for the 99th percentile to rest on more than a handful.
ticks=${1:-600}
frames_run frame "$ticks" synced
