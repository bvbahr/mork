#!/usr/bin/env bash
# The lead's obligations after the squash merge of a unit's branch is committed on main (`mise run
# integrate <unit> <branch> (--local-gate | --reuse-ci) [--review-fix <review>:<finding>]`, AGENTS.md's Drive, `integrate` and
# `cadence`), run
# from the main checkout as one command so none depends on memory. The integration commit is HEAD.
#   1. check: main is checked out, clean (untracked files too, which are never touched), and at the
#      integration commit; origin's main is the merge, its log commit, behind it, or past it by commits
#      of records alone (the other session's, `origin`; anything else past it is refused, naming the
#      commit), and what a first push would carry is one
#      commit on one parent over commits of records alone (`ancestry`); the merge's diff against its first
#      parent is not empty (records when it changes only `.work/`, code otherwise); the project log
#      reads, every code commit of main since the last review's has its record (the count is main's
#      history, not a checkpoint) and, for a counted merge, the review is not due (`harness integrate
#      cadence`, one reading of both); the branch's local and remote tips are one and, on a run again, the first run's (`tip`);
#      for a code merge about to be pushed, its tests: `--local-gate` says the lead's local gate passed
#      on it, `--reuse-ci` has this command find a green run of the branch whose tested commit's tree
#      is the merge's (`reuse`), and none or both is refused, as is a reuse that finds no such run.
#      Nothing is written until all of that holds;
#   2. push: main at that commit, before any other commit; for code `mise run sizes`, then the
#      `ci.yml` run of main's push for that commit, polled every 120 s until it ends;
#   3. prune the branch (integrate-prune.sh; the harness's `tips`, `integrated` and `worktrees`): only
#      when CI ended green, its tip is unmoved since the first run and its changes are exactly the
#      integration commit's, with its agent worktrees first; what is kept is reported;
#   4. prune builds: `mise run prune-builds --remove`, on a green run too;
#   5. log: one record on the project unit (`harness integrate log-line`), committed and that commit
#      pushed, whatever CI ended as: a pushed code revision counts (or, named by `--review-fix`, is
#      exempt) with its run and outcome, and the branch run it reused, if it did, and the command then fails if the run was not green, its
#      repair a merge of its own. When the other session's records came on top meanwhile, main moves to
#      origin's and the record is committed on top of them, that one commit pushed, never theirs as its own;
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
# And no replacement ref (refs/replace) of this repository: it would change the parents and the changes
# every ancestry and records read here is made of.
export GIT_NO_REPLACE_OBJECTS=1

# The repository whose Actions run ci.yml (AGENTS.md, Drive, ci).
ci_repository=bvbahr/mork
ci_poll_seconds=120
ci_poll_limit=30
# How many of the branch's newest dispatched runs a reuse looks through.
branch_run_limit=100

usage="usage: integrate.sh <unit> <branch> (--local-gate | --reuse-ci) [--review-fix <review>:<finding>]"
die() { echo "integrate: $*" >&2; exit 1; }

# review_fix: the overarching review and finding the merge repairs, empty for a merge that is none (the
# harness judges the name, and the log, which holds that review).
# gate: how the merge's own tests are accounted for before main is pushed, said by the lead because
# only the lead's run of the local gate can be told (`--local-gate`); or checked here (`--reuse-ci`),
# where a green run of the branch tested the tree this merge has.
unit="" branch="" review_fix="" gate=""
while [ $# -gt 0 ]; do
    case $1 in
        --local-gate | --reuse-ci)
            [ -z "$gate" ] || die "one of --local-gate and --reuse-ci, not both"
            gate=${1#--}
            ;;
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

# The integration commit is HEAD, or, as a run is run again after its own log commit, the commit that
# one names (the harness reads it); that candidate is verified below, once the merge's mode is known.
head=$(git rev-parse HEAD)
# A run that took the other session's records in and stopped is at their commit: the integration commit it
# noted for that HEAD names it.
adopted=""
[ ! -f "$out/integrate/adopted/$head" ] || adopted=$(< "$out/integrate/adopted/$head")
read -r integration log_commit <<< "$(harness integrate commits "$unit" "$adopted")"
[ "$log_commit" != - ] || log_commit=""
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
    harness integrate log-commit "$project_state" "$state/log-line" "$mode" "$unit" "$short" "$(git rev-parse "$log_commit^")" "$log_commit" \
        || die "$head is named as the log commit of $short but is not what this command commits: nothing is done"
fi

# Whether the merge is logged already, which merge it is, the review its count runs from. The count is
# main's history, read once by the harness: it refuses a log or history that does not read, a code commit
# before this one that lacks its record (a run that stopped after its push left one), an exemption that
# names no finding of its review, and only then a counted merge when the review is due.
cadence=$(harness integrate cadence "$project_state" "$mode" "$unit" "$integration" "$review_fix")
read -r logged count review <<< "$cadence"

# read_origin: sets remote_main and origin_state, where origin's main stands against this run (the
# harness judges): behind the merge, at it, at the run's log commit, or past either by commits of records
# alone, which the other session pushed meanwhile. Anything else is refused, naming the commit.
# The harness is told the tip this run saw last, and refuses a main that did not go forward from it, or
# that is not on what the run's main sits on (a rewind). Main where it was, with the same log commit
# and HEAD, is the same answer.
origin_read="" origin_seen=""
read_origin() {
    local now
    now=$(git ls-remote --heads origin refs/heads/main | cut -f1)
    [ -n "$now" ] || die "origin has no main"
    [ "$now:$log_commit:$head" != "$origin_read" ] || return 0
    remote_main=$now
    git cat-file -e "$remote_main^{commit}" 2> /dev/null || git fetch --quiet origin refs/heads/main 2> /dev/null || true
    origin_state=$(harness integrate origin "$integration" "$log_commit" "$head" "$origin_seen" "$remote_main")
    origin_read=$now:$log_commit:$head
    origin_seen=$now
}
read_origin

# Whether main is pushed at the merge now (a run again finds it there, gated by its first run). What goes
# out then is the merge's whole ancestry, not the diff that was classified: the merge is one commit on one
# parent, and what origin lacks below it is commits of records alone.
pushing=no
[ "$origin_state" != behind ] || pushing=yes
if [ "$pushing" = yes ]; then
    harness integrate ancestry "$integration" "$remote_main" || die "$short is not pushed: nothing is done"
fi

# The tip this run integrates, the first run's when there was one (the harness refuses a branch whose
# tips differ or are nowhere, another run's checkpoint, and a tip that moved).
checkpoint=$state/checkpoint
tip=$(harness integrate tip "$checkpoint" "$short" "$unit" "$branch" "$mode")

# The merge's tests, before main is pushed: a code merge is pushed only when the lead says its local
# gate ran, or a green run of the branch tested the tree it has (the harness judges the runs, newest
# first). A merge that says neither, or whose reuse finds no such run, is refused: it never goes out
# untested. A push already made (a run again) was gated by its first run.
gate_reuse=""
if [ "$mode" != records ] && [ "$pushing" = yes ]; then
    [ -n "$gate" ] || die "a code merge is pushed with --local-gate (its merged result passed \`mise run check && mise run analysis && timeout 10m mise run test\`) or --reuse-ci (a green run of the branch tested its tree): $usage"
    if [ "$gate" = reuse-ci ]; then
        runs=$(gh run list -R "$ci_repository" --workflow ci.yml --branch "$branch" --event workflow_dispatch \
            --limit "$branch_run_limit" --json databaseId,headSha,status,conclusion \
            --jq '.[] | "\(.databaseId) \(.headSha) \(.status) \(.conclusion)"') \
            || die "gh could not list the CI runs of $branch"
        # gh lists the newest runs only: a list that is full may hide an eligible older one, which the
        # refusal says apart from a branch with no such run at all.
        listed=$(printf '%s\n' "$runs" | grep -c . || true)
        searched=""
        [ "$listed" -lt "$branch_run_limit" ] || searched=" (no eligible run within the newest $branch_run_limit of the branch's runs; an older one is not looked for)"
        gate_reuse=$(harness integrate reuse "$integration" "$runs") \
            || die "the local gate is needed$searched: run \`mise run check && mise run analysis && timeout 10m mise run test\` on $short and integrate with --local-gate"
        echo "integrate: gate: CI run ${gate_reuse%% *} of $branch tested this merge's tree ${gate_reuse##* }; the local suite is not run"
    fi
fi

# ---- the checks hold: from here on state is written
mkdir -p "$state"
harness integrate checkpoint "$checkpoint" "$unit" "$branch" "$mode" "$tip"

# ---- 2. push, sizes, CI
if [ "$pushing" = yes ]; then
    printf '%s\n' "$gate_reuse" > "$state/gate"
    git push --quiet --force-with-lease="refs/heads/main:$remote_main" origin "$integration:refs/heads/main"
    echo "integrate: pushed main at $short"
fi
# Origin's main for the rest of the run is read again at each step: the other session's records on top
# of it are taken in, anything else is refused, and so is a main that went back.
assert_origin() {
    read_origin
    [ "$origin_state" != behind ] || die "origin's main is $remote_main, behind the $short this run pushed: nothing more is done"
}
# adopt_origin: records came on top of the merge. Main moves to origin's by one git operation, which moves
# the ref, the index and the tree together and refuses a checkout that has changes of another's, after
# the checkout is asserted to be as this run left it: a fast-forward, or, for this run's own log commit
# (which is only the record, the harness has proved) that origin's main does not hold, a `reset --keep`,
# the one place a commit is dropped. Main is then origin's, or is as it was, so a run again finds one of
# the two (the note below tells the run again which merge it is of in the new one). The log, as origin's has
# it now, is read again: a completion of the merge in it is the other session's (elsewhere, and red when its
# CI was), else the record this run wrote already (its own log commit, or the uncommitted record) is
# written again from the saved line, so that the log commit goes on top of what origin has and pushes
# nothing else. Once for each main origin has had.
elsewhere=no adopted_at=""
adopt_origin() {
    local rewrite=no fresh
    [ "$adopted_at" != "$remote_main" ] || return 0
    assert_checkout "$head"
    read_tree
    [ -z "$log_commit" ] && [ "$tree" != pending ] || rewrite=yes
    mkdir -p "$out/integrate/adopted"
    printf '%s\n' "$integration" > "$out/integrate/adopted/$remote_main"
    [ "$tree" != pending ] || git restore --source=HEAD --staged --worktree -- "$project_state"
    if [ "$remote_main" != "$head" ]; then
        if [ -n "$log_commit" ]; then
            git reset --quiet --keep "$remote_main"
        else
            git merge --quiet --ff-only "$remote_main"
        fi
        [ "$(git rev-parse HEAD)" = "$remote_main" ] || die "main is not origin's $remote_main after taking in its records: nothing more is done"
    fi
    head=$remote_main log_commit="" adopted_at=$remote_main
    fresh=$(harness integrate cadence "$project_state" "$mode" "$unit" "$integration" "$review_fix")
    read -r logged count review <<< "$fresh"
    case $logged in
        no) if [ "$rewrite" = yes ]; then dp note "$project_id" log "$(< "$state/log-line")"; logged=yes; fi ;;
        red) elsewhere=yes red=yes ;;
        *) elsewhere=yes ;;
    esac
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
# The other session's records are taken in before the branch is pruned: a completion of the merge among them
# may be red, whose branch the repair starts from.
if [ "$origin_state" = ahead ]; then
    adopt_origin
fi
if [ "$red" = no ]; then
    prune_branch
    mise run prune-builds --remove
fi

# ---- 5. log
# log_and_push: the record (written, or written already), committed on main as it is and that commit,
# by its id, pushed.
log_and_push() {
    if [ "$logged" = no ]; then
        # Kept before it is written, so that a retry knows the change it finds is this command's.
        local gate_logged=""
        [ ! -f "$state/gate" ] || gate_logged=$(< "$state/gate")
        harness integrate log-line "$mode" "$unit" "$short" "$ci" "$count" "$review" "$review_fix" "$gate_logged" > "$state/log-line"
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
        # What is pushed below is this commit by its id: only the child, of the main this run checked (the
        # head, which is origin's own commit when it took the other session's records in), that inserts the
        # saved record, so a commit another process made in between is never pushed with it.
        harness integrate log-commit "$project_state" "$state/log-line" "$mode" "$unit" "$short" "$head" "$log_commit" \
            || die "the log commit $log_commit is not the child of $short inserting the saved record alone (main moved under this run): nothing more is pushed"
    fi
    read_tree
    [ "$tree" = clean ] || die "the checkout is not clean after the log commit"
    assert_origin
    # Bound to the origin's main this run saw, and only a fast-forward from it: a main that moved or went
    # back since is a refusal, and the next run goes on top of what is there.
    case $origin_state in
        log | ahead-of-log) ;;
        *)
            harness integrate fast-forwards "$remote_main" "$log_commit" || die "nothing is pushed"
            git push --quiet --force-with-lease="refs/heads/main:$remote_main" origin "$log_commit:refs/heads/main"
            ;;
    esac
}

assert_checkout "$head"
assert_origin
if [ "$origin_state" = ahead ]; then
    adopt_origin
fi
if [ "$elsewhere" = no ]; then
    log_and_push
fi

for item in "${kept[@]}"; do echo "integrate: KEPT $item"; done
harness integrate review-due "$mode" "$count" "$review"
if [ "$red" = yes ]; then
    echo "integrate: KEPT branch $branch: CI of main at $short did not end green${ci:+ ($ci)}; the merge is logged as it stands, and its repair is a merge of its own" >&2
    exit 1
fi
