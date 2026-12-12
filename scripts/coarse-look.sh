#!/usr/bin/env bash
# The terrain's first coarse ring by daylight, for the owner's look (task/beam): `coarse-look.sh 48|32` has the
# windowed client shoot content/sets/coarse-look-<distance>'s viewpoints, the same for both distances but where the
# coarse rings start (the first at 48 or 32 m, the second at 96 or 64), into coarse-look-<distance>-viewpoints in the run folder. Evidence, not a measurement.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
case "${1:-}" in
    48 | 32) ;;
    *)
        echo "usage: coarse-look.sh 48|32" >&2
        exit 2
        ;;
esac
# A visit keeps its session through the viewpoints' flight only with actors in it, so a headless player joins.
frames_seats=("")
# Five viewpoints hold 1.5 s each, which the visit must outlast.
frames_run "coarse-look-$1" "coarse-look-$1" 1200 synced
