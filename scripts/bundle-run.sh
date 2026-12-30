#!/usr/bin/env bash
# Runs one named measurement or check from inside a bundle: `bundle-run.sh <run> [args]`, or
# `bundle-run.sh --list` for the names, `--measurements` for the ones that are measurements,
# `--drawn` for the ones that draw, `--recorded` for the ones the results store keeps. The
# run table lives in the harness (tools/harness/src/runs.rs, `harness runs`), which answers both
# these lists and whether a run measures in its environment (budget.sh's budget_run_measures).
# A run that draws with no display to draw on is refused (exit 2) before anything else
# (budget_run_display): a refusal, unlike a void, is not mended by a quieter machine, so it waits for none.
# So is a run that measures under MORK_DEPLOY_TARGET from a bundle of any content tree but the measured view's, below.
# Its logs and shots land under out/ of the bundle, where deploy.sh collects them. That answer goes
# into its logs first (budget_run_tell), by which deploy holds them: a run that measures must bring
# back a complete stamp (`harness logs-hold`), one that measures nothing need not.
# Given a lock as MORK_MEASURE_LOCK, as deploy gives the target's, the run goes through budget.sh's
# gate (budget_run_wait): a measurement waits for a quiet machine without the lock, then takes it
# exclusively itself, and its script holds it on the descriptor it inherits, finds itself measured
# and does not wait again. A run that measures nothing, evidence or a measurement drawn in software,
# takes the lock exclusively without the wait, so that no measured run shares the machine with it,
# and is never void.
set -euo pipefail
shopt -s inherit_errexit
here=$(cd "$(dirname "$0")/.." && pwd)
# The bundle carries the one content tree it was made from, as its own out/content, whatever the caller selected.
unset MORK_MEASURED_VIEW

case "${1:-}" in
    --list | --measurements | --drawn | --recorded)
        if [ ! -f "$here/Cargo.toml" ]; then
            MORK_OUT=$here/out
            export MORK_OUT
            unset CARGO_TARGET_DIR
        fi
        . "$here/scripts/env.sh"
        harness runs "$1"
        exit $?
        ;;
esac

# The bundle runs its own binaries and writes under itself, whatever the caller's environment says.
MORK_OUT=$here/out
export MORK_OUT
unset CARGO_TARGET_DIR
# The bundle's paths, its harness among them, which the run scripts reach through env.sh as well.
. "$here/scripts/env.sh"
. "$here/scripts/budget.sh"
# The void rule's limits as the bundle was built with them (bundle.sh writes them from mise.toml), so
# that a run here judges by them as a checkout's run does (`harness run-verdict`).
set -a
# shellcheck source=/dev/null # written by bundle.sh
. "$here/measure.env"
set +a
# The crash scenario must not leave a core file on the machine.
ulimit -c 0

run=${1:?usage: bundle-run.sh <run> [args]; bundle-run.sh --list names the runs}
shift

budget_run_listed --list "$run" \
    || { echo "bundle-run: unknown run '$run'; bundle-run.sh --list names the runs" >&2; exit 2; }

# A run that measures under MORK_DEPLOY_TARGET, which deploy.sh sets, is the reference machine's evidence, and its
# budgets are judged at the measured view (`reference_view`, env.sh): from a bundle of any other tree, the shipped
# one or one whose provenance says none or another, it is refused, as nothing it printed would be that view's. A run that measures nothing judges no budget, and a run on another machine, an archive's,
# carries no MORK_DEPLOY_TARGET: neither is refused.
if [ -n "${MORK_DEPLOY_TARGET:-}" ] && budget_run_measures "$run"; then
    tree=$(harness stamp part "$here/provenance" content) \
        || { echo "bundle-run: $here/provenance names no content tree, so the bundle's view is unknown" >&2; exit 2; }
    [ "$tree" = "$reference_view" ] || {
        echo "bundle-run: $run measures on $MORK_DEPLOY_TARGET from a bundle of the content tree '$tree', not of the" \
            "measured view '$reference_view' the budgets are judged at, which deploy.sh makes the bundle of" >&2
        exit 2
    }
fi

no_arguments() { [ "$#" -eq 0 ] || { echo "bundle-run: $run takes no arguments" >&2; exit 2; }; }

case "$run" in
    scenarios) no_arguments "$@"; script=scenarios.sh; set -- all ;;
    scenario-world) no_arguments "$@"; script=scenarios.sh; set -- world ;;
    frame) script=""; set -- run "$run" "$@" ;;
    frame-unsynced) script=""; set -- run "$run" "$@" ;;
    frame-players | frame-eyes | frame-walk | frame-build | frame-beam | frame-beam-night | frame-beam-glow | frame-beams | frame-beams-coarse | frame-beam-near | frame-beam-glow-near | frame-wall | frame-cracks-wall | frame-cracks-scattered | frame-struck-near | frame-struck-near-night | frame-struck-wood | frame-struck-wood-night) no_arguments "$@"; script=""; set -- run "$run" ;;
    horde-d256-night-lit) no_arguments "$@"; script=""; set -- run "$run" ;;
    crowd | chase) script=""; set -- run "$run" "$@" ;;
    crowd-d128 | crowd-d128-night | crowd-d256 | crowd-d256-night | crowd-d256-near | crowd-d256-night-near | crowd-d256-night-near-lit | crowd-d128-told | new-ground-d256-night-lit | crowd-d256-told-near | crowd-d256-told-night-near-lit | town-street-night-lit | town-street-walk | town-street-walk-1080 | village-walk | border-walk | join-quit) no_arguments "$@"; script=""; set -- run "$run" ;;
    doll-grounded) no_arguments "$@"; script=""; set -- run "$run" ;;
    pitch | walkers | action | first-person) no_arguments "$@"; script=""; set -- run "$run" ;;
    sky-day | sky-night | sky-day-enclosed | sky-night-enclosed) no_arguments "$@"; script=""; set -- run "$run" ;;
    glow | glow-unlit | glow-cave | glow-cave-unlit | glow-cave-day | glow-hand | glow-roof | glow-slates | glow-beam | glow-beam-own | glow-beam-coarse | glow-beam-own-coarse) no_arguments "$@"; script=""; set -- run "$run" ;;
    cracks-look | cracks-look-night) no_arguments "$@"; script=""; set -- run "$run" ;;
    coarse-look-48 | coarse-look-32) no_arguments "$@"; script=""; set -- run "$run" ;;
    wood-light | wood-light-beam | wood-light-lamp | yard-light | yard-light-night | yard-light-lamp | tunnel-lamp) no_arguments "$@"; script=""; set -- run "$run" ;;
    still-light | still-marks) script=""; set -- run "$run" "$@" ;;
    darkened-terrain | darkened-actors | darkened-plants | darkened-plants-beam | darkened-plants-lamp) no_arguments "$@"; script=""; set -- run "$run" ;;
    dig) script=""; set -- run "$run" "$@" ;;
    ui-screen) script=""; set -- run "$run" "$@" ;;
    shot) no_arguments "$@"; script=""; set -- run "$run" ;;
    client-test) no_arguments "$@"; script=""; set -- run client-test linux ;;
    world) script=world.sh ;;
    # A trial a run, not one run with an argument, as deploy keeps one log folder a unit and run.
    trial-actors | trial-view | trial-players) no_arguments "$@"; script=trial.sh; set -- "${run#trial-}" ;;
esac

budget_run_display "$run"
# The folder of the run's logs, where deploy.sh looks for the answer whether it measures and for its
# stamps; the answer is there before a void at the wait ends the run.
mkdir -p "$MORK_OUT/run"
budget_run_tell "$run" "$MORK_OUT/run"
[ -z "${MORK_MEASURE_LOCK:-}" ] || budget_run_wait "$run" "$MORK_MEASURE_LOCK"

# When the connection that started the run drops, or the run is interrupted, nothing is left running.
if [ -n "$script" ]; then
    "$here/scripts/$script" "$@" &
else
    harness "$@" &
fi
child=$!
trap 'kill_tree "$child"; exit 129' HUP INT TERM
status=0
wait "$child" || status=$?
exit "$status"
