#!/usr/bin/env bash
# The lead's obligations after the squash merge of a unit's branch is committed on main (`mise run
# integrate <unit> <branch> [--review-fix <review>:<finding>]`, AGENTS.md's Drive, `integrate` and
# `cadence`), run
# from the main checkout as one command so none depends on memory. The integration commit is HEAD.
#   1. check: main is checked out, clean (untracked files too, which are never touched), and at the
#      integration commit; origin's main is not ahead of it; the merge's diff against its first
#      parent is not empty (records when it changes only `.work/`, code otherwise); the project log
#      reads, every code commit of main since the last review's has its record (the count is main's
#      history, not a checkpoint) and, for a counted merge, the review is not due (`harness integrate
#      cadence`, one reading of both); the branch's local and remote tips are one and, on a run again, the first run's (`tip`). Nothing
#      is written until all of that holds;
#   2. push: main at that commit, before any other commit; for code `mise run sizes`, then the
#      `ci.yml` run of main's push for that commit, polled every 120 s until it ends;
#   3. prune the branch (integrate-prune.sh; the harness's `tips`, `integrated` and `worktrees`): only
#      when CI ended green, its tip is unmoved since the first run and its changes are exactly the
#      integration commit's, with its agent worktrees first; what is kept is reported;
#   4. prune builds: `mise run prune-builds --remove`, on a green run too;
#   5. log: one record on the project unit (`harness integrate log-line`), committed and that commit
#      pushed, whatever CI ended as: a pushed code revision counts (or, named by `--review-fix`, is
#      exempt) with its run and outcome, and the command then fails if the run was not green, its
#      repair a merge of its own;
#   6. review due: after the third counted merge it says so, and a fourth is refused until the
#      lead has performed the review and logged its reset record.
# It never forces: the pushes are plain, the remote branch is deleted only against its expected
# SHA, no worktree is removed that is dirty, locked, the demo's or not an agent's. A run that stops
# is run again at the same commit: its checkpoint (the commit's full SHA in the build folder, with the
# unit, branch, mode and the branch's tip) must agree, the records it wrote are not written twice, and
# a log record written but not committed is committed as it is. This script runs the steps in a line;
# every reading of records, patches, worktree listings and CI state, and every judgement on them, is
# the harness's (tools/harness/src/integrate), as D-SW75FPCZYXXXX77O has it.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/integrate-prune.sh"
# One git context: the checkout's own repository and index. The harness's git commands clear these
# variables; so do the script's, or an index of the caller's would be one the checks read and another
# the commit wrote.
# shellcheck disable=SC2046 # the variables' names are words
unset $(git rev-parse --local-env-vars)

# The repository whose Actions run ci.yml (AGENTS.md, Drive, ci).
ci_repository=bvbahr/mork
ci_poll_seconds=120
ci_poll_limit=30

usage="usage: integrate.sh <unit> <branch> [--review-fix <review>:<finding>]"
die() { echo "integrate: $*" >&2; exit 1; }

# review_fix: the overarching review and finding the merge repairs, empty for a merge that is none (the
# harness judges the name, and the log, which holds that review).
unit="" branch="" review_fix=""
while [ $# -gt 0 ]; do
    case $1 in
        --review-fix)
            [ $# -ge 2 ] && [ -n "$2" ] || die "--review-fix names the review and the finding it repairs: --review-fix <review>:<finding>"
            review_fix=$2
            shift
            ;;
        -*) die "$usage" ;;
        *)
            if [ -z "$unit" ]; then unit=$1
            elif [ -z "$branch" ]; then branch=$1
            else die "$usage"
            fi
            ;;
    esac
    shift
done
{ [ -n "$unit" ] && [ -n "$branch" ]; } || die "$usage"
case $unit in *[[:space:]]*) die "the unit's name has whitespace: $unit" ;; esac
git check-ref-format --branch "$branch" > /dev/null || die "$branch is no branch name"
[ "$branch" != main ] || die "main is the branch integrated into"

repository=$(git rev-parse --show-toplevel)
cd "$repository"
kept=()

# ---- 1. check: reads only
[ "$(git symbolic-ref --short -q HEAD || true)" = main ] || die "main is not checked out here"
projects=(.work/project/*/STATE.md)
[ "${#projects[@]}" -eq 1 ] && [ -f "${projects[0]}" ] || die "no single project unit under .work/project"
project_state=${projects[0]}
project_folder=$(basename "$(dirname "$project_state")")
project_id=${project_folder:0:18}

# The integration commit is HEAD, or, as a run is run again after its own log commit, the commit
# under that one; that candidate is verified below, once the merge's mode is known.
head=$(git rev-parse HEAD)
integration=$head log_commit=""
if git rev-parse -q --verify HEAD~1 > /dev/null \
    && [ "$(git log -1 --format=%s HEAD)" = "drive: $unit merged $(git rev-parse --short=8 HEAD~1)" ]; then
    integration=$(git rev-parse HEAD~1) log_commit=$head
fi
short=${integration:0:8}
state=$out/integrate/$integration

# read_tree: sets tree to "clean", to "pending" when the only change is the one log record this command
# wrote and did not commit, else to "dirty" (the harness judges). A failure of git's status is a
# failure of the command.
read_tree() { tree=$(harness integrate tree "$project_state" "$state/log-line"); }
# assert_checkout <expected HEAD>: main is where it was, and nothing else changed.
assert_checkout() {
    [ "$(git symbolic-ref --short -q HEAD || true)" = main ] || die "main is not checked out any more"
    [ "$(git rev-parse HEAD)" = "$1" ] || die "main moved from $1 to $(git rev-parse HEAD)"
    read_tree
    [ "$tree" != dirty ] || die "the checkout changed:
$(git status --short --untracked-files=all)"
}

read_tree
[ "$tree" != dirty ] || die "the checkout is not clean (changes or untracked files, which are left as they are):
$(git status --short --untracked-files=all)"
# How the merge is logged, by what it changes (the harness reads the diff).
mode=$(harness integrate mode "$integration" "$review_fix")
echo "integrate: $short is a $mode merge"

# A commit taken for this command's own log commit is that, whole: it inserts, as its only change,
# the record this command saved, and the record completes this merge.
if [ -n "$log_commit" ]; then
    harness integrate log-commit "$project_state" "$state/log-line" "$mode" "$unit" "$short" \
        || die "$head is named as the log commit of $short but is not what this command commits: nothing is done"
fi

# Whether the merge is logged already, which merge it is, the review its count runs from. The count is
# main's history, read once by the harness: it refuses a log or history that does not read, a code commit
# before this one that lacks its record (a run that stopped after its push left one), an exemption that
# names no finding of its review, and only then a counted merge when the review is due.
cadence=$(harness integrate cadence "$project_state" "$mode" "$unit" "$integration" "$review_fix")
read -r logged count review <<< "$cadence"

remote_main=$(git ls-remote --heads origin refs/heads/main | cut -f1)
[ -n "$remote_main" ] || die "origin has no main"
if [ "$remote_main" != "$integration" ] && [ "$remote_main" != "$log_commit" ] \
    && ! { git cat-file -e "$remote_main^{commit}" 2> /dev/null && git merge-base --is-ancestor "$remote_main" "$integration"; }; then
    die "origin's main $remote_main is not $short, nor behind it, nor its log commit"
fi

# The tip this run integrates, the first run's when there was one (the harness refuses a branch whose
# tips differ or are nowhere, another run's checkpoint, and a tip that moved).
checkpoint=$state/checkpoint
tip=$(harness integrate tip "$checkpoint" "$short" "$unit" "$branch" "$mode")

# ---- the checks hold: from here on state is written
mkdir -p "$state"
harness integrate checkpoint "$checkpoint" "$unit" "$branch" "$mode" "$tip"

# ---- 2. push, sizes, CI
if [ "$remote_main" != "$integration" ] && [ "$remote_main" != "$log_commit" ]; then
    git push --quiet origin "$integration:refs/heads/main"
    echo "integrate: pushed main at $short"
fi
# What origin's main is for the rest of the run; anything else is somebody's push in between.
expected_main=$integration
[ "$remote_main" != "$log_commit" ] || expected_main=$log_commit
assert_origin() {
    local actual
    actual=$(git ls-remote --heads origin refs/heads/main | cut -f1)
    [ "$actual" = "$expected_main" ] || die "origin's main is ${actual:-gone}, not the $expected_main this run left: nothing more is done"
}

# ci_run: what the ci.yml run main's push left for the integration commit ended as, once it ended: its
# id on stdout and status 0 when it is green; its id and outcome and status 4 when it is not, and, after
# the polls ran out, the last id seen (none when none) as unfinished. The merge is logged either way: a
# pushed code revision does not drop out of the count with its CI.
ci_run() {
    local attempt line verdict seen=none
    for ((attempt = 0; attempt < ci_poll_limit; attempt++)); do
        line=$(gh run list -R "$ci_repository" --workflow ci.yml --commit "$integration" \
            --branch main --event push --limit 1 --json databaseId,status,conclusion \
            --jq '.[] | "\(.databaseId) \(.status) \(.conclusion)"') || line=""
        [ -z "$line" ] || seen=${line%% *}
        # The harness judges the line: the run's id when it is green, 4 and the run with its outcome
        # when it ended any other way, and 3 while it is not finished.
        verdict=0
        harness integrate ci-verdict "$line" || verdict=$?
        case $verdict in
            0 | 4) return "$verdict" ;;
            3) ;;
            *) exit "$verdict" ;;
        esac
        sleep "$ci_poll_seconds"
    done
    echo "$seen unfinished"
    return 4
}

ci="" red=no
if [ "$mode" != records ] && [ "$logged" = no ]; then
    assert_checkout "$head"
    if [ ! -f "$state/sizes" ]; then
        mise run sizes
        : > "$state/sizes"
    fi
    ci_status=0
    ci=$(ci_run) || ci_status=$?
    case $ci_status in
        0) echo "integrate: CI run $ci of main at $short is green" ;;
        4) red=yes ;;
        *) exit "$ci_status" ;;
    esac
elif [ "$logged" = red ]; then
    red=yes
fi

# ---- 3. prune the branch, 4. prune builds: not after a red run, whose branch the repair may start from
assert_checkout "$head"
assert_origin
if [ "$red" = no ]; then
    prune_branch
    mise run prune-builds --remove
fi

# ---- 5. log
assert_checkout "$head"
assert_origin
if [ "$logged" = no ]; then
    # Kept before it is written, so that a retry knows the change it finds is this command's.
    harness integrate log-line "$mode" "$unit" "$short" "$ci" "$count" "$review" "$review_fix" > "$state/log-line"
    dp note "$project_id" log "$(< "$state/log-line")"
fi
if [ -z "$log_commit" ]; then
    read_tree
    if [ "$tree" = pending ]; then
        git add -- "$project_state"
        git commit --quiet -m "drive: $unit merged $short

Work: $project_id" -- "$project_state"
    fi
    log_commit=$(git rev-parse HEAD)
fi
read_tree
[ "$tree" = clean ] || die "the checkout is not clean after the log commit"
assert_origin
if [ "$expected_main" != "$log_commit" ]; then
    git push --quiet origin "$log_commit:refs/heads/main"
fi

for item in "${kept[@]}"; do echo "integrate: KEPT $item"; done
harness integrate review-due "$mode" "$count" "$review"
if [ "$red" = yes ]; then
    echo "integrate: KEPT branch $branch: CI of main at $short did not end green${ci:+ ($ci)}; the merge is logged as it stands, and its repair is a merge of its own" >&2
    exit 1
fi
