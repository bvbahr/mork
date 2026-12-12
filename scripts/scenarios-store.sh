#!/usr/bin/env bash
# Keeps the measured scenarios' runs in the results store, each change to it a commit of its own:
#   scenarios-store.sh record <deploy logs folder>   a deploy's run kept as a new entry, then compared
#                                                    with the runs before it; deploy.sh calls it once
#                                                    the logs are back whole
#   scenarios-store.sh compare <id>                  an entry kept but not compared, compared
#   scenarios-store.sh pin <id>                      a run within every budget pinned as the anchor of
#                                                    its run on its machine, which the lead or the
#                                                    owner does
# (`harness scenarios record`, `compare` and `pin`). The store is `scenarios/` on the project's
# `dert shelf` unless overridden; without either the command fails.
#   MORK_SCENARIOS_STORE     overrides the store's folder (required for the daily timer)
#   MORK_SCENARIOS_KIND      why a recorded run was made: main, branch (the default, a unit's claim)
#                            or bisect
#   MORK_SCENARIOS_CONFIRMS  the id of the run a recorded one runs again to confirm, if any
# A store in a git repository gets a commit of what changed, pushed, as the shelf it lives in is kept
# in sync with its origin; a push that fails is said and left for the next, and a store in no repository
# of its own is kept uncommitted, which is said, while one git refuses fails (shelf.sh). A recorded entry is
# committed whether or not its comparison then succeeds, so the store keeps every run it was given,
# and one left uncompared is owed its comparison (`harness scenarios due`).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/shelf.sh"

usage="usage: scenarios-store.sh <record <deploy logs folder> | compare <id> | pin <id>>
Store: scenarios/ on the project's dert shelf, or set MORK_SCENARIOS_STORE to an existing directory."
[ $# -eq 2 ] || { echo "$usage" >&2; exit 2; }
store=$(shelf_store scenarios MORK_SCENARIOS_STORE)

# Commits the store's `$1` with the message `$2`, and pushes it; pinning the id already pinned changes
# nothing, and nothing is committed.
keep() { shelf_keep "$store" "$2" scenarios-store "$1"; }

case $1 in
    record)
        logs=$2
        if [ "$(< "$logs/status")" = 0 ] && [ ! -f "$logs/run/report.json" ]; then
            echo "scenarios-store: $logs passed unjudged, as the run measures nothing there, so it is not kept"
            exit 0
        fi
        shelf_prepare "$store" MORK_SCENARIOS_STORE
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
