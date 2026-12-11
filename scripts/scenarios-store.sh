#!/usr/bin/env bash
# Keeps the measured scenarios' runs in the results store, each change to it a commit of its own:
#   scenarios-store.sh record <deploy logs folder>   a deploy's run kept as a new entry, then compared
#                                                    with the runs before it; deploy.sh calls it once
#                                                    the logs are back whole
#   scenarios-store.sh compare <id>                  an entry kept but not compared, compared
#   scenarios-store.sh pin <id>                      a run within every budget pinned as the anchor of
#                                                    its run on its machine, which the lead or the
#                                                    owner does
# (`harness scenarios record`, `compare` and `pin`). The store is the host's, from its own config,
# so no repo file names it:
#   MORK_SCENARIOS_STORE     the store's folder; unset, nothing is kept, and the script says so
#   MORK_SCENARIOS_KIND      why a recorded run was made: main, branch (the default, a unit's claim)
#                            or bisect
#   MORK_SCENARIOS_CONFIRMS  the id of the run a recorded one runs again to confirm, if any
# A store in a git repository gets a commit of what changed, pushed, as the shelf it lives in is kept
# in sync with its origin; a push that fails is said and left for the next. A recorded entry is
# committed whether or not its comparison then succeeds, so the store keeps every run it was given,
# and one left uncompared is owed its comparison (`harness scenarios due`).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

usage="usage: scenarios-store.sh <record <deploy logs folder> | compare <id> | pin <id>>"
[ $# -eq 2 ] || { echo "$usage" >&2; exit 2; }
store=${MORK_SCENARIOS_STORE:-}
if [ -z "$store" ]; then
    echo "scenarios-store: MORK_SCENARIOS_STORE names no results store on this host, so nothing is kept" >&2
    exit 0
fi

# Commits the store's `$1` with the message `$2`, and pushes it, when the store is a git repository.
keep() {
    git -C "$store" rev-parse --is-inside-work-tree > /dev/null 2>&1 || return 0
    git -C "$store" add -- "$1"
    # Pinning the id already pinned changes nothing, and nothing is committed.
    ! git -C "$store" diff --cached --quiet -- "$1" || return 0
    git -C "$store" commit -q -m "$2" -- "$1"
    git -C "$store" push -q || echo "scenarios-store: the store's commit \"$2\" is not pushed yet" >&2
}

case $1 in
    record)
        logs=$2
        if [ "$(< "$logs/status")" = 0 ] && [ ! -f "$logs/run/report.json" ]; then
            echo "scenarios-store: $logs passed unjudged, as the run measures nothing there, so it is not kept"
            exit 0
        fi
        mkdir -p -- "$store"
        id=$(harness scenarios record "$logs" "$store" "${MORK_SCENARIOS_KIND:-branch}" \
            ${MORK_SCENARIOS_CONFIRMS:+"$MORK_SCENARIOS_CONFIRMS"})
        compared=0
        harness scenarios compare "$store" "$id" || compared=$?
        keep "runs/$id" "scenarios: $id"
        echo "scenarios-store: recorded $id in $store"
        exit "$compared"
        ;;
    compare)
        harness scenarios compare "$store" "$2"
        keep "runs/$2" "scenarios: $2 compared"
        ;;
    pin)
        harness scenarios pin "$store" "$2"
        keep anchors "scenarios: $2 pinned as an anchor"
        ;;
    *) echo "$usage" >&2; exit 2 ;;
esac
