#!/usr/bin/env bash
# The suite's measured run on the measuring host, from the build host (D-P3OJF4OCK3VFPXCE):
# `suite-measure.sh [commit]`, main by default. Pushes the commit to the measuring host's checkout and
# runs `mise run test --measured` there, bare, streaming its lines back, and says last how it ended.
# Its exit status is the run's (test.sh: 3 for a void run); 255 is ssh's, when it lost the host after
# the push, which hangs up a run there, unjudged; a run that did not start, here or there (a host it
# cannot reach fails the push), says `suite-measure: not started: <why>` and exits 2. The suite judges itself there (test.sh), with the
# lock and the quiet wait of the host's own config; this only takes it there. The host comes from
# this host's own config, so no repo file names it:
#   MORK_SUITE_HOST  the ssh destination (required)
#   MORK_SUITE_DIR   the checkout there, relative to its home unless absolute (default devel/mork);
#                    mise is on its login shell's PATH
# The commit is pushed as the checkout's branch `measured` and checked out there detached, under a
# lock of the checkout's own held across the run, so that a second run waits rather than change the
# tree under the first; the push itself comes before that lock, so a second caller's push runs under
# the first's run, as other processes' load, which can void it but not falsify it. A checkout with
# changes of its own, untracked files among them, measures nothing, as the run would not be the
# commit's. The checkout stays as the run left it: detached at the measured commit, which `measured`
# names, its `main` where it was.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

die() { echo "suite-measure: not started: $*" >&2; exit 2; }

[ "$#" -le 1 ] || die "usage: suite-measure.sh [commit]"
wanted=${1:-main}
commit=$(git -C "$here" rev-parse --verify --quiet "$wanted^{commit}") || die "$wanted names no commit"
host=${MORK_SUITE_HOST:-}
[ -n "$host" ] || die "MORK_SUITE_HOST names the ssh destination of the measuring host, in this host's own config"
dir=${MORK_SUITE_DIR:-devel/mork}

GIT_SSH_COMMAND='ssh -o BatchMode=yes' git -C "$here" push --quiet --force "$host:$dir" "$commit:refs/heads/measured" \
    || die "could not push $commit to $host:$dir"

# Run by the login shell there, given the checkout, the commit and how long to wait for the lock: two
# hours, the quiet wait's hour (TEST_QUIET_WAIT_SECONDS) and another run's suite many times over. A
# process a run left behind holds the lock, which every process of the run inherits, and would hold
# the next run for ever.
# shellcheck disable=SC2016 # expanded there
there='not_started() { echo "suite-measure: not started: $*" >&2; exit 2; }
cd "$1" || not_started "no checkout $1"
lock=$(git rev-parse --git-path suite-measure.lock) || not_started "$PWD is no checkout"
{ exec 8>> "$lock"; } 2> /dev/null || not_started "cannot open $PWD/$lock"
if ! flock -n 8; then
    echo "suite-measure: waiting for the measured run in $PWD to end"
    flock -w "$3" 8 || not_started "$PWD/$lock still held after $3 s; a process of an earlier run may hold it"
fi
changes=$(git status --porcelain) || not_started "git cannot tell whether $PWD has changes"
[ -z "$changes" ] || not_started "$PWD has changes of its own, so nothing is measured"
git -c advice.detachedHead=false checkout --quiet --detach "$2" || not_started "cannot check out $2"
exec mise run test --measured'

echo "suite-measure: $commit on $host"
status=0
remote_run "$host" "$(quote bash -lc "$there" suite-measure "$dir" "$commit" 7200)" | strip_cr || status=$?
echo "suite-measure: the run of $commit on $host exited $status"
exit "$status"
