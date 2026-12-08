#!/bin/sh
# The actors' stress run: the frame scenario with a crowd far past play's in its session,
# `crowd.sh [actors] [ticks]`, to find where the composer and the actors' draws stop fitting their
# shares (D-CBCY4M2MH23FPM7A); a small count draws it for a shot. A crowd that outgrows the
# refresh would be held to it, which would hide how far past it the crowd is, so the run does not
# wait for the refresh; frames.sh says how such a run is still kept honest.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
# The horde the actor budget is set for.
actors=${1:-300}
ticks=${2:-600}
frames_run crowd "$ticks" unsynced --actors "$actors"
