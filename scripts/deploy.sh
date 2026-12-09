#!/bin/sh
# Runs a measurement or check on another machine from a bundle built here:
# `deploy.sh <unit> <run> [args]`; bundle-run.sh --list names the runs.
# Builds, ships the bundle to a folder named after the unit, the bundle's name (see stamp.sh) and the
# run, runs it there and brings the logs back to $MORK_OUT/deploy/<unit>-<name>/<run>/: the console
# output, the exit status, the bundle's provenance, run/ and shots/. Whether the run passed or not,
# the target's folder is removed afterwards, and the exit status is the run's, except that a
# measurement whose logs hold no complete stamp fails. The target comes from the host's own config, so no
# repo file names it:
#   MORK_DEPLOY_HOST    the ssh destination (required)
#   MORK_DEPLOY_DIR     the run folder there, relative to its home unless absolute (default mork-runs)
#   MORK_DEPLOY_ENV     NAME=value words set for the run there, for what the target's own session
#                       would provide: MORK_DISPLAY=:0 draws a shot on its X display, DRI_PRIME=1
#                       picks its discrete GPU
set -eu
. "$(dirname "$0")/env.sh"

die() { echo "deploy: $*" >&2; exit 2; }

runs=$("$here/scripts/bundle-run.sh" --list)
usage="usage: deploy.sh <unit> <run> [args]; the runs: $(printf '%s\n' "$runs" | tr '\n' ' ')"
[ "$#" -ge 2 ] || die "$usage"
unit=$1
run=$2
shift 2
case "$unit" in
    ''|-*|*[!A-Za-z0-9-]*) die "a unit is letters, digits and dashes, not starting with a dash" ;;
esac
printf '%s\n' "$runs" | grep -qx -- "$run" || die "$usage"
host=${MORK_DEPLOY_HOST:?MORK_DEPLOY_HOST names the ssh destination}
remote_root=${MORK_DEPLOY_DIR:-mork-runs}
case "$remote_root" in
    *..*) die "MORK_DEPLOY_DIR must not contain .." ;;
esac

# quote <word>...: the words as one shell-safe string, for the command line the target's shell reads.
quote() {
    separator=""
    for word in "$@"; do
        printf "%s'%s'" "$separator" "$(printf %s "$word" | sed "s/'/'\\\\''/g")"
        separator=" "
    done
}

# remote <command>: runs a command line, built here and quoted, in the target's shell. It never
# asks for a password and reads nothing from here. The one that streams the bundle up is separate.
# shellcheck disable=SC2029 # the command is built and quoted here, so it expands here
remote() { ssh -o BatchMode=yes -n "$host" "$1"; }
# remote_run <command>: the same on a terminal there, so that an interrupt here hangs up the run.
# shellcheck disable=SC2029
remote_run() { ssh -q -o BatchMode=yes -n -tt "$host" "$1"; }

# What this run left on either machine goes, however it ended.
bundle=""
folder=""
root=$(quote "$remote_root")
# shellcheck disable=SC2086 # the variable is a list of words
run_env=$(quote ${MORK_DEPLOY_ENV:-})
# shellcheck disable=SC2329 # called by the trap
cleanup() {
    [ -z "$bundle" ] || rm -rf -- "$bundle"
    # The root goes too, once nothing else lives in it.
    [ -z "$folder" ] || remote "rm -rf -- $folder; rmdir -- $root 2> /dev/null || true" \
        || echo "deploy: could not remove $folder on $host" >&2
}
trap cleanup EXIT
trap 'exit 130' INT
trap 'exit 143' TERM

began=$(date +%s)
# The bundle is made of what was just built, and names the code that the build recorded.
"$here/scripts/build.sh" linux --bundle
bundle=$("$here/scripts/bundle.sh")
echo "bundle: $(du -sh "$bundle" | cut -f1)"
version=$(awk '$1 == "name" { print $2 }' "$bundle/provenance")

folder=$(quote "$remote_root/$unit-$version-$run")
remote "rm -rf -- $folder && mkdir -p -- $folder"
tar -C "$bundle" -czf - . | ssh -o BatchMode=yes "$host" "tar -xzf - -C $folder"

logs=$out/deploy/$unit-$version/$run
rm -rf -- "$logs"
mkdir -p -- "$logs"
# The pseudo-terminal adds carriage returns, and the pipe hides the run's own exit status.
{
    code=0
    remote_run "cd $folder && env $run_env scripts/bundle-run.sh $(quote "$run" "$@")" || code=$?
    echo "$code" > "$logs/status"
} | tr -d '\r' | tee "$logs/console.log"
status=$(cat "$logs/status")

# Only the shots may be missing: a run that makes none. The folders the run's players and servers
# keep their keys in stay behind whole, to be removed with the bundle: a private key, or a copy
# left half written, is never carried off as a log.
remote "cd $folder && set -- -C out run && { [ ! -d out/shots ] || set -- \"\$@\" shots; } && tar --exclude='*-data' --exclude='*-player' -czf - \"\$@\" -C .. provenance" \
    | tar -xzf - -C "$logs" || true
if [ ! -d "$logs/run" ]; then
    echo "deploy: the logs did not come back from $host" >&2
    [ "$status" -ne 0 ] || status=1
fi
# A measurement that did not bring a complete stamp back measured nothing.
if "$here/scripts/bundle-run.sh" --measurements | grep -qx -- "$run"; then
    "$here/scripts/stamp.sh" verify-folder "$logs/run" || [ "$status" -ne 0 ] || status=1
fi
echo "logs: $logs"
echo "deploy: $run took $(($(date +%s) - began)) s from start to logs back, exit $status"
exit "$status"
