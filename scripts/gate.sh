#!/usr/bin/env bash
# The gate of a code merge (`mise run gate`, AGENTS.md's Drive, `integrate`): check, analysis and test
# of the commit checked out in the worktree it is called in, run by the lead in the branch's own
# worktree, without the lock on main. A pass is noted by the commit's whole id in the clone's shared
# git folder (mork-gate), which every worktree sees and git does not track, and `integrate` merges
# only code that a noted commit holds. What passed has to be that commit: a tree that is not clean,
# untracked files too, before or after, and a HEAD that moved, are refused and note nothing.
set -euo pipefail
shopt -s inherit_errexit
# The checkout is the one the current folder is in, never one an inherited variable names.
# shellcheck disable=SC2046 # the variables' names are words
unset $(git rev-parse --local-env-vars)

die() { echo "gate: $*" >&2; exit 1; }
[ $# -eq 0 ] || die "usage: gate.sh"

cd "$(git rev-parse --show-toplevel)"
# clean <when>
clean() {
    local changes
    changes=$(git status --porcelain --untracked-files=all)
    [ -z "$changes" ] || die "the tree is not clean $1, so nothing is noted:
$changes"
}

clean "before the gate"
commit=$(git rev-parse --verify HEAD)
notes=$(git rev-parse --path-format=absolute --git-common-dir)/mork-gate

mise run check
mise run analysis
timeout 10m mise run test

[ "$(git rev-parse --verify HEAD)" = "$commit" ] \
    || die "HEAD moved from $commit to $(git rev-parse HEAD) during the gate: nothing is noted"
clean "after the gate"

# Whole or not at all: written beside, under a name that is no commit id, and renamed into place.
mkdir -p "$notes"
part=$(mktemp "$notes/part.XXXXXX")
printf '%s\n' "$commit" > "$part"
mv "$part" "$notes/$commit"
echo "gate: passed at $commit"
