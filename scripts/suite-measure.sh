#!/usr/bin/env bash
# The suite's measured run on the measuring host, from the build host (D-P3OJF4OCK3VFPXCE):
# `suite-measure.sh [commit]`, main by default. Pushes the commit to the measuring host's checkout and
# runs `mise run test --measured` there, bare, streaming its lines back; the exit status is that
# run's (test.sh: 3 for a void run), 255 when ssh could not reach the host, 2 when the run was not
# started. The suite judges itself there (test.sh), with the lock and the quiet wait of the host's own
# config; this only takes it there. The host comes from this host's own config, so no repo file
# names it:
#   MORK_SUITE_HOST  the ssh destination (required)
#   MORK_SUITE_DIR   the checkout there, relative to its home unless absolute (default devel/mork);
#                    mise is on its login shell's PATH
# The commit is pushed as the checkout's branch `measured` and checked out there detached, under a
# lock of the checkout's own held across the run, so that a second run waits rather than change the
# tree under the first. A checkout with changes of its own measures nothing, as the run would not be
# the commit's.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

die() { echo "suite-measure: $*" >&2; exit 2; }

[ "$#" -le 1 ] || die "usage: suite-measure.sh [commit]"
wanted=${1:-main}
commit=$(git -C "$here" rev-parse --verify --quiet "$wanted^{commit}") || die "$wanted names no commit"
host=${MORK_SUITE_HOST:?MORK_SUITE_HOST names the ssh destination of the measuring host}
dir=${MORK_SUITE_DIR:-devel/mork}

git -C "$here" push --quiet --force "$host:$dir" "$commit:refs/heads/measured" \
    || die "could not push $commit to $host:$dir"

# Run by the login shell there, given the checkout and the commit. Every failure before the run exits
# 2, which no judged run does.
# shellcheck disable=SC2016 # expanded there
there='cd "$1" || exit 2
lock=$(git rev-parse --git-path suite-measure.lock) && exec 8>> "$lock" || exit 2
flock -n 8 || { echo "suite-measure: waiting for the measured run in $PWD to end"; flock 8; } || exit 2
git diff --quiet HEAD -- || { echo "suite-measure: $PWD has changes of its own, so nothing is measured" >&2; exit 2; }
git -c advice.detachedHead=false checkout --quiet --detach "$2" || exit 2
exec mise run test --measured'

echo "suite-measure: $commit on $host"
# On a terminal there, so that an interrupt here hangs up the run, which a signal leaves unjudged
# (test.sh); the terminal adds carriage returns, taken off line by line as the lines come. pipefail
# gives ssh's status, the run's.
# shellcheck disable=SC2029 # the command is built and quoted here, so it expands here
ssh -q -o BatchMode=yes -n -tt "$host" "$(quote bash -lc "$there" suite-measure "$dir" "$commit")" | sed -u 's/\r$//'
