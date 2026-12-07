#!/bin/sh
# The standing frame scenario without the wait on the screen's refresh, `frame-unsynced.sh [ticks]`:
# a frame that waits shows only whether its work fits a refresh, and this one shows by how much it
# does or does not, which is what a change to the view's cost is judged by.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
frames_run frame-unsynced "${1:-$frames_standing_ticks}" unsynced
