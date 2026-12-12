#!/usr/bin/env bash
# Runs one named measurement or check from inside a bundle: `bundle-run.sh <run> [args]`, or
# `bundle-run.sh --list` for the names, `--measurements` for the ones that are measurements,
# `--drawn` for the ones that draw, `--recorded` for the ones the results store keeps. The
# lists below are where the runs are named; whether a run measures is budget.sh's
# budget_run_measures' answer from them and the run's environment.
# A run that draws with no display to draw on is refused (exit 2) before anything else
# (budget_run_display): a refusal, unlike a void, is not mended by a quieter machine, so it waits for none.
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

runs="scenarios scenario-world frame frame-unsynced frame-players frame-eyes frame-beam frame-beam-glow frame-beams frame-beams-coarse frame-beams-probe frame-beams-coarse-probe frame-beam-near frame-beam-glow-near crowd doll-grounded pitch walkers action first-person sky-day sky-night sky-day-enclosed sky-night-enclosed glow glow-unlit glow-cave glow-cave-unlit glow-cave-day glow-hand glow-beam glow-beam-own glow-beam-coarse coarse-look-48 coarse-look-32 darkened-terrain darkened-actors dig ui-screen shot client-test world trial-actors trial-view trial-players"
# doll-grounded, pitch, walkers, action and first-person are evidence of the doll (its size against the world, its
# pitch, its gait as others see it, its strike, itself seen from its eyes), sky-day and sky-night of the sky at noon and at midnight, sky-day-enclosed and
# sky-night-enclosed of an unlit tunnel then, glow and glow-unlit of a player by night with the glowstick and
# without, glow-cave and glow-cave-unlit the same in a hollow under rock, glow-cave-day glow-cave by day in fog,
# glow-hand of a player that took a dimmer glowstick into its hand, glow-beam one that took the flashlight (glow-beam-own the windowed client's own, glow-beam-coarse over coarser terrain), and darkened-terrain and darkened-actors of the
# never-darker check failing a shader darkened on purpose, and coarse-look-48 and coarse-look-32 of the terrain by
# day with its coarse rings from 48 and 96 m and from 32 and 64 m, and both frame-beams probes with the
# client counting what its beams do (beam_probe.h), its timings inflated by the counting: not measurements.
measurements="scenarios scenario-world frame frame-unsynced frame-players frame-eyes frame-beam frame-beam-glow frame-beams frame-beams-coarse frame-beam-near frame-beam-glow-near crowd dig ui-screen shot world trial-actors trial-view trial-players"
# The runs that draw, measurements and evidence alike: MORK_SOFTWARE_RENDER=1 without MORK_DISPLAY
# draws them in software, which measures nothing, and without either they are refused (env.sh's
# display_needed).
drawn="scenarios frame frame-unsynced frame-players frame-eyes frame-beam frame-beam-glow frame-beams frame-beams-coarse frame-beams-probe frame-beams-coarse-probe frame-beam-near frame-beam-glow-near crowd doll-grounded pitch walkers action first-person sky-day sky-night sky-day-enclosed sky-night-enclosed glow glow-unlit glow-cave glow-cave-unlit glow-cave-day glow-hand glow-beam glow-beam-own glow-beam-coarse coarse-look-48 coarse-look-32 darkened-terrain darkened-actors dig ui-screen shot trial-actors trial-view"
# The measured scenarios, which deploy.sh keeps in the results store once they are back
# (scenarios-store.sh): the scenarios whole, and the world alone, undrawn, for a claim it answers.
recorded="scenarios scenario-world"
# shellcheck disable=SC2086 # the lists are words
case "${1:-}" in
    --list) printf '%s\n' $runs; exit 0 ;;
    --measurements) printf '%s\n' $measurements; exit 0 ;;
    --drawn) printf '%s\n' $drawn; exit 0 ;;
    --recorded) printf '%s\n' $recorded; exit 0 ;;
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

case " $runs " in
    *" $run "*) ;;
    *) echo "bundle-run: unknown run '$run'; bundle-run.sh --list names the runs" >&2; exit 2 ;;
esac

no_arguments() { [ "$#" -eq 0 ] || { echo "bundle-run: $run takes no arguments" >&2; exit 2; }; }

case "$run" in
    scenarios) no_arguments "$@"; script=scenarios.sh; set -- all ;;
    scenario-world) no_arguments "$@"; script=scenarios.sh; set -- world ;;
    frame) script=frame.sh ;;
    frame-unsynced) script=frame-unsynced.sh ;;
    frame-players | frame-eyes | frame-beam | frame-beam-glow | frame-beams | frame-beams-coarse | frame-beams-probe | frame-beams-coarse-probe | frame-beam-near | frame-beam-glow-near) no_arguments "$@"; script=frame-players.sh; set -- "${run#frame-}" ;;
    crowd) script=crowd.sh ;;
    doll-grounded) no_arguments "$@"; script=doll-grounded.sh ;;
    pitch) no_arguments "$@"; script=pitch.sh ;;
    walkers) no_arguments "$@"; script=walkers.sh ;;
    action) no_arguments "$@"; script=action.sh ;;
    first-person) no_arguments "$@"; script=first-person.sh ;;
    sky-day | sky-night | sky-day-enclosed | sky-night-enclosed) no_arguments "$@"; script=sky.sh; set -- "${run#sky-}" ;;
    glow | glow-unlit | glow-cave | glow-cave-unlit | glow-cave-day | glow-hand | glow-beam | glow-beam-own | glow-beam-coarse) no_arguments "$@"; script=glow.sh; set -- "$run" ;;
    coarse-look-48 | coarse-look-32) no_arguments "$@"; script=coarse-look.sh; set -- "${run#coarse-look-}" ;;
    darkened-terrain | darkened-actors) no_arguments "$@"; script=darkened.sh; set -- "${run#darkened-}" ;;
    dig) script=dig.sh ;;
    ui-screen) script=ui-screen.sh ;;
    shot) no_arguments "$@"; script=play.sh; set -- "$MORK_OUT/shots/visit.png" ;;
    client-test) no_arguments "$@"; script=client-test.sh; set -- linux ;;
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

# kill_tree <pid>: the process and everything below it, children first. The scripts start their
# servers under timeout, which moves them to a process group of their own that a hangup misses.
# shellcheck disable=SC2329 # called by the trap
kill_tree() {
    for child in $(pgrep -P "$1"); do kill_tree "$child"; done
    kill "$1" 2> /dev/null || true
}

# When the connection that started the run drops, or the run is interrupted, nothing is left running.
"$here/scripts/$script" "$@" &
child=$!
trap 'kill_tree "$child"; exit 129' HUP INT TERM
status=0
wait "$child" || status=$?
exit "$status"
