#!/bin/sh
# The standing frame scenario at the far view, `frame-far.sh [ticks]`: the shipped content with the
# visit's radius and fog of content-variants/far-view.json, the view play is meant to reach. It is
# kept so that the gap between that view and the one play ships is measured, under a stamp, and
# seen to close. The reference machine does not yet draw it within a refresh, and a wait on the
# refresh would hide by how much, so the run does not wait for it, as crowd.sh does not.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
far_view=$(content_variant far-view)
frames_run frame-far "${1:-$frames_standing_ticks}" unsynced --content "$far_view"
