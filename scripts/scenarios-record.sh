#!/usr/bin/env bash
# Keeps a deploy's run of the measured scenarios in the results store and compares it with the runs
# before it (`harness scenarios record` and `compare`), `scenarios-record.sh <deploy logs folder>`,
# which deploy.sh calls once the logs are back whole. The store is the host's, from its own config,
# so no repo file names it:
#   MORK_SCENARIOS_STORE     the store's folder; unset, the run is not recorded, and says so
#   MORK_SCENARIOS_KIND      why the run was made: main, branch (the default, a unit's claim) or bisect
#   MORK_SCENARIOS_CONFIRMS  the id of the run this one runs again to confirm, if any
# A store in a git repository gets a commit of the entry, pushed, as the shelf it lives in is kept in
# sync with its origin; a push that fails is said and left for the next.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

logs=${1:?usage: scenarios-record.sh <deploy logs folder>}
store=${MORK_SCENARIOS_STORE:-}
if [ -z "$store" ]; then
    echo "scenarios-record: MORK_SCENARIOS_STORE names no results store on this host, so $logs is not recorded" >&2
    exit 0
fi
mkdir -p -- "$store"
id=$(harness scenarios record "$logs" "$store" "${MORK_SCENARIOS_KIND:-branch}" ${MORK_SCENARIOS_CONFIRMS:+"$MORK_SCENARIOS_CONFIRMS"})
harness scenarios compare "$store" "$id"
echo "scenarios-record: recorded $id in $store"
git -C "$store" rev-parse --is-inside-work-tree > /dev/null 2>&1 || exit 0
git -C "$store" add -- "runs/$id"
git -C "$store" commit -q -m "scenarios: $id" -- "runs/$id"
git -C "$store" push -q || echo "scenarios-record: the store's commit of $id is not pushed yet" >&2
