#!/bin/sh
# Runs a measurement or check on another machine from a bundle built here:
# `deploy.sh <unit> bench|shot|client-test [args]`.
# Ships the bundle to <unit>-<commit> under the target's run folder, runs it there, and brings the
# logs back to $MORK_OUT/deploy/<unit>-<commit>/, whether the run passed or not. Exits with the
# run's status. The target comes from the host's own config, so no repo file names it:
#   MORK_DEPLOY_HOST    the ssh destination (required)
#   MORK_DEPLOY_DIR     the run folder there, relative to its home unless absolute (default mork-runs)
set -eu
. "$(dirname "$0")/env.sh"

unit=${1:?usage: deploy.sh <unit> bench|shot|client-test [args]}
run=${2:?usage: deploy.sh <unit> bench|shot|client-test [args]}
shift 2
host=${MORK_DEPLOY_HOST:?MORK_DEPLOY_HOST names the ssh destination}
remote_root=${MORK_DEPLOY_DIR:-mork-runs}

commit=$(git -C "$here" rev-parse --short=10 HEAD)
[ -z "$(git -C "$here" status --porcelain)" ] || commit=$commit-dirty
name=$unit-$commit
began=$(date +%s)

bundle=$("$here/scripts/bundle.sh")
echo "bundle: $(du -sh "$bundle" | cut -f1)"

# quote <word>...: the words as one shell-safe string, for the command line the target's shell reads.
quote() {
    separator=""
    for word in "$@"; do
        printf "%s'%s'" "$separator" "$(printf %s "$word" | sed "s/'/'\\\\''/g")"
        separator=" "
    done
}

# remote <command>: runs a command line, built here and quoted, in the target's shell.
# shellcheck disable=SC2029 # the command is built and quoted here, so it expands here
remote() { ssh "$host" "$1"; }

folder=$(quote "$remote_root/$name")
remote "rm -rf $folder && mkdir -p $folder"
tar -C "$bundle" -czf - . | remote "tar -xzf - -C $folder"

# The target runs the bundle's own script; it needs only a shell and the GPU driver.
status=0
remote "cd $folder && env -u DISPLAY scripts/bundle-run.sh $(quote "$run" "$@")" || status=$?

logs=$out/deploy/$name
mkdir -p "$logs"
remote "cd $folder/out && tar -czf - run shots 2> /dev/null" | tar -xzf - -C "$logs" || true
echo "logs: $logs"
echo "deploy: $run took $(($(date +%s) - began)) s from start to logs back, exit $status"
exit "$status"
