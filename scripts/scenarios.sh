#!/usr/bin/env bash
# The measured scenarios (D-XZPKTZAKR3B25SHE), `scenarios.sh <all|world>`: the world scenario, a server
# and its crowd and viewer in one process, then the roof's worlds, a server each on a clean and a
# lossy link (world.sh's `scenario::world`), then, for all, the drawn parts, a whole visit's frames
# without the wait on the refresh (frame-unsynced.sh), the frames of the eight players the server is
# sized for, all eight in view, then from the eyes of one of them with only its own body in view
# (frame-players.sh), and the UI's screen (ui-screen.sh). The unsynced frame part, which judges the
# first frame on the client's own span, the GPU's wake left out (D-CBCY4M2MH23FPM7A). It follows the
# world, which draws nothing, so its client meets the GPU cold, as a player does, and the whole span
# from launch and sokol's span, which it reports beside the budget, compare run to run, where a part
# that follows a drawn one may meet it awake; each client's log says how it met it (env.sh's
# gpu_power). Each part runs under a stamp of its own and goes through the gate as its script does; a
# part that does not pass ends the run with its status, so a void part voids the run (exit 3) and is
# run again. A run that measures, as budget.sh's budget_run_measures says by its name, is then judged
# by the budgets trials.json names for each part (`harness scenarios judge`), which writes report.json
# and report.md beside the logs, and fails when a figure broke its budget. bundle-run.sh runs it as
# `scenarios` and `scenario-world`, and deploy.sh keeps what it brings back in the results store
# (scenarios-store.sh).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$here/scripts/budget.sh"

case "${1:-}" in
    all) run=scenarios parts="world frame-unsynced frame-players frame-eyes ui-screen" ;;
    world) run=scenario-world parts=world ;;
    *) echo "usage: scenarios.sh <all|world>" >&2; exit 2 ;;
esac
# The drawn parts would refuse with no display only once the world part had waited and run.
budget_run_display "$run"

for part in $parts; do
    began=$(date +%s)
    status=0
    case $part in
        world) "$here/scripts/world.sh" --ignored --exact scenario::world || status=$? ;;
        frame-players) "$here/scripts/frame-players.sh" players || status=$? ;;
        frame-eyes) "$here/scripts/frame-players.sh" eyes || status=$? ;;
        *) "$here/scripts/$part.sh" || status=$? ;;
    esac
    echo "scenarios: $part took $(($(date +%s) - began)) s, exit $status"
    [ "$status" -eq 0 ] || exit "$status"
done

budget_answer "$run"
if [ "$budget_answer" != measures ]; then
    echo "scenarios: $run measures nothing here, so it is not judged"
    exit 0
fi
harness scenarios judge "$run_dir" "$run"
