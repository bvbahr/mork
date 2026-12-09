#!/usr/bin/env bash
# The actors trial's rung run, `crowd.sh [actors]`: the crowd of the trial-actors set
# (content/sets/trial.libsonnet), one kind, framed by its measured viewpoint, read over its window;
# given a count, a crowd of that many, else the set's. It finds where the composer and the actors'
# draws stop fitting their shares (D-CBCY4M2MH23FPM7A); a small count draws it for a shot. A crowd
# that outgrows the refresh would be held to it, which would hide how far past it the crowd is, so
# the run does not wait for the refresh; frames.sh says how such a run is still kept honest.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
case $# in
    0) frames_run crowd trial-actors window unsynced ;;
    1) frames_run crowd trial-actors window unsynced --actors "$1" ;;
    *) echo "usage: crowd.sh [actors]" >&2; exit 2 ;;
esac
