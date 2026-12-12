#!/usr/bin/env bash
# The standing frame scenario without the wait on the screen's refresh, `frame-unsynced.sh [ticks | content set]`:
# a frame that waits shows only whether its work fits a refresh, and this one shows by how much it
# does or does not, which is what a change to the view's cost is judged by. Given a count, or nothing,
# it runs the base set for that many ticks; given a content set, a measured one such as a view trial's
# rung (content/sets/trial-view-<m>.content.ts), it reads that set's measured window.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
case "${1:-$frames_standing_ticks}" in
    *[!0-9]*) frames_run frame-unsynced "$1" window unsynced ;;
    *) frames_run frame-unsynced base "${1:-$frames_standing_ticks}" unsynced ;;
esac
