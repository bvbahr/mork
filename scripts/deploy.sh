#!/usr/bin/env bash
# Runs a measurement or check on the reference machine from a bundle built here, on the build host:
# `deploy.sh <unit> <run> [args]`; bundle-run.sh --list names the runs.
# Builds, ships the bundle, of the measured view's content tree (content/measured, `reference_view` in
# env.sh), to a folder named after the unit, the bundle's name (`harness stamp`) and the
# run, runs it there and brings the logs back to $MORK_OUT/deploy/<unit>-<name>/<run>/: the console
# output, the exit status, the bundle's provenance, run/ and shots/. Whether the run passed or not,
# the target's folder is removed afterwards, and the exit status is the run's, except that logs that
# did not come back whole fail (a fetch that failed or was cut short, or no run/ or provenance among
# them; what did arrive is kept; a run refused before it began, which made none, brings back only its
# console and status), and so do logs that hold no complete stamp, unless the target's
# answer in them says the run measures nothing. That answer comes back in the logs (bundle-run.sh),
# as only the run's own environment there, MORK_DEPLOY_ENV's display or software render among it,
# decides it (budget.sh's budget_run_measures, `harness logs-hold`). The measured scenarios' logs
# (the harness's run table, `harness runs --recorded`) then go into the results store (scenarios-store.sh, which says what of
# the host's config it reads).
# It takes its locks itself, so it is run bare, never under a flock(1) of the caller's: the build
# holds this host's measurement lock (MORK_MEASURE_LOCK, when the host names one) shared, as every
# build here does, what deploy does on the target besides the run holds the target's shared
# (locked), and the run there takes the target's lock exclusively itself (bundle-run.sh), a
# measurement after it waited for a quiet target, a run that measures nothing without the wait, so
# that no other measured run, no other deploy's shipping, and no build when the target is this
# host, shares the machine with it. The build's lock is let go
# before the target's is asked for, so a target that is this host and names the same file waits for
# nothing but other runs. The target comes from the host's own config, so no repo file names it:
#   MORK_DEPLOY_HOST    the ssh destination (required)
#   MORK_DEPLOY_LOCK    the file there that every measured run on it holds exclusively, relative to
#                       its home unless absolute (required)
#   MORK_DEPLOY_DIR     the run folder there, relative to its home unless absolute (default mork-runs)
#   MORK_DEPLOY_ENV     NAME=value words set for the run there, for what the target's own session
#                       would provide: MORK_DISPLAY=:0 draws a shot on its X display, DRI_PRIME=1
#                       picks its discrete GPU
# The run there is told the target's lock as MORK_MEASURE_LOCK, which it takes so (bundle-run.sh,
# budget.sh), and the target as MORK_DEPLOY_TARGET, and is given a run's own variables set here
# (forwarded, below).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/budget.sh"

die() { echo "deploy: $*" >&2; exit 2; }

# Under a caller's flock(1) of this host's lock deploy would wait for itself: on its build's shared
# hold behind the caller's exclusive one, or on the run's exclusive hold when the target is this host.
if [ -n "${MORK_MEASURE_LOCK:-}" ]; then
    # Assigned first, so that a harness that did not build fails deploy rather than answer.
    held=$(harness lock-held "$MORK_MEASURE_LOCK")
    [ "$held" = none ] || die "deploy takes its locks itself; run it bare, not under a flock of $MORK_MEASURE_LOCK"
fi

runs=$(harness runs --list)
usage="usage: deploy.sh <unit> <run> [args]; the runs: $(printf '%s\n' "$runs" | tr '\n' ' ')"
[ "$#" -ge 2 ] || die "$usage"
unit=$1
run=$2
shift 2
case "$unit" in
    ''|-*|*[!A-Za-z0-9-]*) die "a unit is letters, digits and dashes, not starting with a dash" ;;
esac
# A here-string, not a pipe: under pipefail a grep -q that exits at its first match can fail the pipe
# with printf's SIGPIPE, and `command` keeps an agent shell's exported grep function out of it.
command grep -qxF -- "$run" <<< "$runs" || die "$usage"
host=${MORK_DEPLOY_HOST:?MORK_DEPLOY_HOST names the ssh destination}
remote_lock=${MORK_DEPLOY_LOCK:?MORK_DEPLOY_LOCK names the file every measured run on the target holds exclusively}
remote_root=${MORK_DEPLOY_DIR:-mork-runs}
case "$remote_root" in
    *..*) die "MORK_DEPLOY_DIR must not contain .." ;;
esac

# locked <command> [seconds]: the command line, for the target's shell, that runs the command under
# the target's measurement lock held shared, by flock(1)'s command form, as a build here holds this
# host's: what deploy does there besides the run, shipping the bundle, bringing the logs back and
# removing them, waits for another's measured run rather than load the machine under it. The
# descriptor flock holds the lock on is inherited by everything the command starts, so the lock is
# let go once nothing of it is left. Given seconds, it waits no longer than that and fails. The path
# is taken from the target's home. Waiting is said on stderr, as the output of some of these is a
# stream of files; the try that finds the lock taken takes nothing and holds nothing.
lock=$(quote "$remote_lock")
locked() {
    bound=""
    [ -z "${2:-}" ] || bound=" -w $2"
    waiting=$(quote "deploy: waiting for a measured run on $host to let go of $remote_lock")
    # The try says waiting only when the lock is taken (its exit 75); any other failure is the
    # second flock's to report.
    printf '%s' "{ flock -s -n -E 75 $lock true || [ \$? -ne 75 ] || echo $waiting >&2; } && flock -s$bound $lock sh -c $(quote "$1")"
}

# The lock as the run there names it, MORK_MEASURE_LOCK: absolute, as the run reads it from its own
# folder, and the target's home is the target shell's to say.
case "$remote_lock" in
    /*) run_lock=$lock ;;
    *) run_lock="\"\$HOME\"/$lock" ;;
esac
# What deploy passes on from here to the run there, when it is set: a trial's rung, MORK_TRIAL_PLAYERS
# for the players scenario, MORK_SQUARE_PASSES and MORK_SQUARE_ASKER, the passes and the case of
# `square_table::bench` (`base`, `nothing`, `far` or `own`), MORK_SIEGE_SCENE, the one scene of
# `siege_ground::bench` in place of the mixed field, MORK_SIEGE_TREES, which stands that field in a
# wood, MORK_MAP_PASSES, the passes of
# `map_squares::bench`, MORK_MAP_OUTWORKS, whether `map_squares::whole::whole_square` puts a porch and a
# chimney on every plan, MORK_FAR_ROWS, the file `far_turns::bench` writes its rows to, and
# MORK_DRIVER_CASE, the one case of `driver_halts::bench` in place of all (world.sh). They are the
# caller's, and change from one deploy to the next, where MORK_DEPLOY_ENV is the host's standing config
# for the target, so the two are kept apart.
forwarded=""
for name in MORK_TRIAL_PLAYERS MORK_MAP_PASSES MORK_MAP_OUTWORKS MORK_FAR_ROWS MORK_SQUARE_PASSES \
    MORK_SQUARE_ASKER MORK_SIEGE_SCENE MORK_SIEGE_TREES MORK_DRIVER_CASE; do
    [ -z "${!name:-}" ] || forwarded+=" $(quote "$name=${!name}")"
done
# And what the run is told of where it runs: the target deploy names, the reference machine (AGENTS.md,
# Drive), which a trial's report records as its machine's provenance (MORK_DEPLOY_TARGET, trial/report.rs).
target=$(quote "MORK_DEPLOY_TARGET=$host")

# The command lines go through env.sh's remote, and the run itself through its remote_run, on a
# terminal there; the one that streams the bundle up is separate, as it reads from here.

# What this run left on either machine goes, however it ended.
handed=""
bundle=""
folder=""
root=$(quote "$remote_root")
# shellcheck disable=SC2086 # the variable is a list of words
run_env=$(quote ${MORK_DEPLOY_ENV:-})
# shellcheck disable=SC2329 # called by the trap
cleanup() {
    [ -z "$handed" ] || rm -f -- "$handed"
    [ -z "$bundle" ] || rm -rf -- "$bundle"
    # The root goes too, once nothing else lives in it. The wait for the lock is bounded: a process
    # the run left behind there still holds it, and would hold deploy's exit for ever; a quarter of an
    # hour outlasts another deploy's measured run, which it is also right to wait for.
    [ -z "$folder" ] || remote "$host" "$(locked "rm -rf -- $folder; rmdir -- $root 2> /dev/null || true" 900)" \
        || echo "deploy: could not remove $folder on $host; a process of the run may still hold $remote_lock there" >&2
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

began=$(date +%s)
# The bundle is made of what was just built, and names the code that the build recorded: the identity
# the build handed over is the one bundle.sh holds the build to (build_lock, env.sh). Both build, so
# both hold this host's measurement lock shared, on a descriptor of this shell's that is closed once
# the bundle is made.
[ -z "${MORK_MEASURE_LOCK:-}" ] || budget_lock_shared deploy "$MORK_MEASURE_LOCK"
handed=$(mktemp)
"$here/scripts/build.sh" linux --bundle "$handed"
built=$(cat "$handed")
# Of the measured view's tree, which the reference machine's budgets are judged at, not the shipped one.
bundle=$(MORK_MEASURED_VIEW=$reference_view "$here/scripts/bundle.sh" "$built")
[ -z "${MORK_MEASURE_LOCK:-}" ] || exec 9>&-
echo "bundle: $(du -sh "$bundle" | cut -f1)"
version=$(harness stamp part "$bundle/provenance" name)

folder=$(quote "$remote_root/$unit-$version-$run")
remote "$host" "$(locked "rm -rf -- $folder && mkdir -p -- $folder")"
tar -C "$bundle" -czf - . | ssh -o BatchMode=yes -o ServerAliveInterval=60 "$host" "$(locked "tar -xzf - -C $folder")"

logs=$out/deploy/$unit-$version/$run
rm -rf -- "$logs"
mkdir -p -- "$logs"
# The pipe hides the run's own exit status.
{
    code=0
    remote_run "$host" "cd $folder && env $run_env$forwarded $target MORK_MEASURE_LOCK=$run_lock scripts/bundle-run.sh $(quote "$run" "$@")" || code=$?
    echo "$code" > "$logs/status"
} | strip_cr | tee "$logs/console.log"
status=$(cat "$logs/status")

# Only the shots may be missing: a run that makes none. The folders the run's players and servers
# keep their keys in stay behind whole, to be removed with the bundle: a private key, or a copy
# left half written, is never carried off as a log. The fetch is whole only when both ends of the
# stream say so, the target's tar and ssh by its status and the extraction here by its own: a
# stream cut short loses later files of run/, the shots or the provenance while what came first
# arrives. What arrived stays, for diagnosis. A run refused before it began (exit 2, bundle-run.sh),
# one that draws with no display among them, made no run/, so there are no logs to fetch: its reason
# is in the console's.
refused=no
fetched=0
if [ "$status" -eq 2 ] && ! remote "$host" "test -d $folder/out/run"; then
    refused=yes
else
    remote "$host" "$(locked "cd $folder && set -- -C out run && { [ ! -d out/shots ] || set -- \"\$@\" shots; } && tar --exclude='*-data' --exclude='*-player' -czf - \"\$@\" -C .. provenance")" \
        | tar -xzf - -C "$logs" || fetched=$?
fi
if [ "$refused" = yes ]; then
    echo "deploy: $run was refused on $host before it began, so it left no logs; why is in $logs/console.log" >&2
elif [ "$fetched" -ne 0 ] || [ ! -d "$logs/run" ] || [ ! -f "$logs/provenance" ]; then
    echo "deploy: the logs did not come back whole from $host (fetch exit $fetched); what came is in $logs" >&2
    [ "$status" -ne 0 ] || status=1
else
    # Logs with no complete stamp are no measurement's, and fail unless they say the run measures nothing.
    held=0
    harness logs-hold "$logs/run" "$run" || held=$?
    [ "$held" -eq 0 ] || [ "$status" -ne 0 ] || status=1
    # A measured scenario's logs that hold go into the results store, and a void run's (exit 3), whose
    # stamp does not hold, as void; logs that cannot be kept fail the deploy, as the run would be lost.
    if { [ "$held" -eq 0 ] || [ "$status" -eq 3 ]; } && budget_run_listed --recorded "$run"; then
        "$here/scripts/scenarios-store.sh" record "$logs" || [ "$status" -ne 0 ] || status=1
    fi
fi
echo "logs: $logs"
echo "deploy: $run took $(($(date +%s) - began)) s from start to logs back, exit $status"
exit "$status"
