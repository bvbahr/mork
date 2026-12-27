#!/usr/bin/env bash
# main's CI since the last overarching review (`mise run main-runs`, AGENTS.md's Drive, `ci`), which
# `integrate` does not wait for: every run that is not green, on records commits too, and each code
# commit up to <tip> (main unless given) that has no run, neither main's nor one dispatched at that
# very commit on another branch. No green run ends the search, as an older run
# can end red after a newer one ended green. It exits 0 when no run is unfinished and none is missing
# (a red one has ended and is told), 3 when one is, and 1 when it cannot tell, GitHub out of reach
# included. `integrate` runs it at its start, and the lead right before a review is logged as done. The
# log is read as <tip> holds it, so what is written there and not committed counts for nothing. The
# harness reads the log and judges the runs (tools/harness/src/integrate/main_runs.rs).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
# shellcheck disable=SC2046 # the variables' names are words
unset $(git rev-parse --local-env-vars)

# The repository whose Actions run ci.yml (AGENTS.md, Drive, ci).
ci_repository=bvbahr/mork
# How many of main's newest runs are asked for; a list that is full may hide older ones, and says so.
run_limit=1000

die() { echo "main-runs: $*" >&2; exit 1; }
[ $# -le 1 ] || die "usage: main-runs.sh [<tip>]"

cd "$(git rev-parse --show-toplevel)"
tip=$(git rev-parse -q --verify "${1:-refs/heads/main}^{commit}") || die "${1:-main} is no commit"
projects=(.work/project/*/STATE.md)
[ "${#projects[@]}" -eq 1 ] && [ -f "${projects[0]}" ] || die "no single project unit under .work/project"
# The log is read as <tip> holds it, not from the file: a review's line written and not committed would
# take for reviewed the very runs that review has to be told of.
log=$(git show "$tip:${projects[0]}") || die "${1:-main} holds no ${projects[0]}"

# No run of a commit after the review's is older than that commit; a day's slack for the date's zone.
since=$(harness integrate review-time <(printf '%s\n' "$log"))
day=$(date -u -d "@$((since - 86400))" +%F)
# listed <what> <gh run list's filter>...: the runs of ci.yml since that day.
listed() {
    local what=$1
    shift
    timeout 60 gh run list -R "$ci_repository" --workflow ci.yml "$@" --created ">=$day" \
        --limit "$run_limit" --json databaseId,headSha,status,conclusion \
        --jq '.[] | "\(.databaseId) \(.headSha) \(.status) \(.conclusion)"' \
        || die "GitHub cannot be reached (gh could not list $what): main's CI is not known to be green"
}
runs=$(listed "main's runs" --branch main)
# What was started by hand, on whatever branch: a run for a code commit that main got none of.
dispatched=$(listed "the dispatched runs" --event workflow_dispatch)
status=0
harness integrate main-runs <(printf '%s\n' "$log") "$tip" "$run_limit" "$runs" "$dispatched" || status=$?
exit "$status"
