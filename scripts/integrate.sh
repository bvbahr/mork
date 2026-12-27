#!/usr/bin/env bash
# The lead's obligations after the squash merge of a unit's branch is committed on main (`mise run
# integrate <unit> <branch> [--reuse-ci] [--review-fix <review>:<finding>]`, AGENTS.md's Drive,
# `integrate` and `cadence`), run from the main checkout as one command so none depends on memory. The
# integration commit is HEAD.
#   1. check: main is checked out, clean (untracked files too, which are never touched), and at the
#      integration commit; neither origin's main nor github's is ahead of it or apart from it; what a
#      push would carry, to either, is one commit on one parent over commits of records alone
#      (`ancestry`);
#      the merge's diff against its first parent is not empty (records when it changes only `.work/`,
#      code otherwise); the project log ends with a newline and reads, every code commit of main since
#      the last review's has its record (the count is main's history, not a checkpoint) and, for a
#      counted merge, the review is not due (`harness integrate cadence`, one reading of both); the
#      branch's local and remote tips are one and, on a run again, the first run's (`tip`); for a code
#      merge, its gate: its code (the top-level `.work/` left out) is that
#      of a commit that passed `mise run gate` or, with `--reuse-ci`, of one a green run of the branch
#      tested (`gated`, `reuse`). Only this command's record of having judged the gate and origin's
#      ancestry for this commit stands for judging them again, once origin has it. Nothing is written
#      until all of that holds. It begins by telling main's CI since the last review (main-runs.sh) and
#      goes on whatever that says. Last, every run sees the pre-push guard installed and heard
#      (`mise run hooks --check pre-push`);
#   2. push: origin's main at that commit, before any other commit, then github's at the same commit,
#      each only where it is not there yet; both through the installed pre-push guard. For code, a few
#      short looks for the id of the `ci.yml` run github's push started, which is not waited for;
#   3. log, right after the pushes, so that the record is on origin within a minute or two: one record
#      on the project unit (`harness integrate log-line`, put into its Log by `log-insert`), committed
#      and that commit pushed to origin: a pushed code revision counts (or, named by `--review-fix`, is
#      exempt), with its run as `unfinished` or `none seen` and the branch run it reused, if it did. A
#      run that ends red is told by main-runs.sh, and its repair is a merge of its own;
#   4. prune the branch (integrate-prune.sh; the harness's `tips`, `integrated` and `worktrees`): only
#      when its tip is unmoved since the first run and its changes are exactly the integration commit's,
#      with its agent worktrees first; what is kept is reported;
#   5. prune builds: `mise run prune-builds --remove`;
#   6. sizes, last, as its release builds take minutes: for code, `mise run sizes`, at the log commit,
#      whose code is the merge's;
#   7. review due: after the third counted merge it says so, and a fourth is refused until the
#      lead has performed the review and logged its reset record.
# `integrate.sh --check <branch> [--reuse-ci]` is the question of 1's gate before the squash is
# committed: it judges the code that is staged and writes nothing, so a squash whose code has not passed
# is dropped with no commit to undo.
# It never forces: the pushes are plain, the remote branch is deleted only against its expected
# SHA, no worktree is removed that is dirty, locked, the demo's or not an agent's. A run that stops
# is run again at the same commit: its checkpoint (the commit's full SHA in the build folder, with the
# unit, branch, mode and the branch's tip) must agree, each remote is looked at by itself, the records it
# wrote are not written twice, and a log record written but not committed is committed as it is. This
# script runs the steps in a line; every reading of records, patches, worktree listings and CI runs, and
# every judgement on them, is the harness's (tools/harness/src/integrate), as D-SW75FPCZYXXXX77O has it.
set -euo pipefail
shopt -s inherit_errexit
scripts=$(cd "$(dirname "$0")" && pwd)
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/integrate-prune.sh"
# One git context: the checkout's own repository and index. The harness's git commands clear these
# variables; so do the script's, or an index of the caller's would be one the checks read and another
# the commit wrote.
# shellcheck disable=SC2046 # the variables' names are words
unset $(git rev-parse --local-env-vars)

# The repository whose Actions run ci.yml (AGENTS.md, Drive, ci).
ci_repository=bvbahr/mork
# How many of the branch's newest dispatched runs a reuse looks through.
branch_run_limit=100
# The looks for the run of main's push, which GitHub lists some seconds after it: how many, how far
# apart, and how long they may take together.
run_looks=5
run_look_pause=4
run_look_seconds=20

usage="usage: integrate.sh <unit> <branch> [--reuse-ci] [--review-fix <review>:<finding>]
       integrate.sh --check <branch> [--reuse-ci]"
die() { echo "integrate: $*" >&2; exit 1; }

# review_fix: the overarching review and finding the merge repairs, empty for a merge that is none (the
# harness judges the name, and the log, which holds that review).
# reuse: a green CI run of the branch stands for the gate, instead of a note of `mise run gate`.
# check: only judge whether what is staged has passed.
unit="" branch="" review_fix="" reuse="" check=""
while [ $# -gt 0 ]; do
    case $1 in
        --reuse-ci) reuse=yes ;;
        --check) check=yes ;;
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
if [ -n "$check" ]; then
    { [ -n "$unit" ] && [ -z "$branch" ] && [ -z "$review_fix" ]; } || die "$usage"
    branch=$unit
else
    { [ -n "$unit" ] && [ -n "$branch" ]; } || die "$usage"
fi
case $unit in *[[:space:]]*) die "the unit's name has whitespace: $unit" ;; esac
git check-ref-format --branch "$branch" > /dev/null || die "$branch is no branch name"
[ "$branch" != main ] || die "main is the branch integrated into"

repository=$(git rev-parse --show-toplevel)
cd "$repository"
kept=()
# Where `mise run gate` notes the commits that passed (gate.sh).
gate_notes=$(git rev-parse --path-format=absolute --git-common-dir)/mork-gate

# judge_gate <merge> <what to say of it>: whether the merge's code has passed, by a note of `mise run
# gate` or, with --reuse-ci, by a green run of the branch (the harness judges both). Sets gate_reuse to
# "<run> <tree>" for a run, empty for a gate. It ends the run when neither holds.
gate_reuse=""
judge_gate() {
    local merge=$1 what=$2 runs listed searched="" passed
    if [ -z "$reuse" ]; then
        passed=$(harness integrate gated "$merge" "$gate_notes") \
            || die "$what: run \`mise run gate\` in the worktree of $branch; if main got new code since its gate, take main into the branch first"
        echo "integrate: gate: $passed passed, and has this merge's code"
        return
    fi
    runs=$(gh run list -R "$ci_repository" --workflow ci.yml --branch "$branch" --event workflow_dispatch \
        --limit "$branch_run_limit" --json databaseId,headSha,status,conclusion \
        --jq '.[] | "\(.databaseId) \(.headSha) \(.status) \(.conclusion)"') \
        || die "gh could not list the CI runs of $branch"
    # gh lists the newest runs only: a list that is full may hide an eligible older one, which the
    # refusal says apart from a branch with no such run at all.
    listed=$(printf '%s\n' "$runs" | grep -c . || true)
    [ "$listed" -lt "$branch_run_limit" ] || searched=" (no eligible run within the newest $branch_run_limit of the branch's runs; an older one is not looked for)"
    gate_reuse=$(harness integrate reuse "$merge" "$runs") \
        || die "$what$searched: run \`mise run gate\` in the worktree of $branch and integrate without --reuse-ci"
    echo "integrate: gate: CI run ${gate_reuse%% *} of $branch tested this merge's code (its tree ${gate_reuse##* }); no gate is needed"
}

# --check: the same judgement on a commit of what is staged, which no ref holds.
if [ -n "$check" ]; then
    [ "$(git symbolic-ref --short -q HEAD || true)" = main ] || die "main is not checked out here"
    ! git diff --cached --quiet || die "nothing is staged: --check judges the squash before it is committed"
    staged=$(git commit-tree "$(git write-tree)" -p HEAD -m "integrate --check of $branch")
    staged_mode=$(harness integrate mode "$staged" "")
    if [ "$staged_mode" = records ]; then
        echo "integrate: what is staged changes records alone and owes no gate"
    else
        judge_gate "$staged" "what is staged is not to be committed (drop it with \`git reset --merge\`)"
    fi
    exit 0
fi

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
# Its subject names the first eight of the full id, as $short below: `--short=8` gives more where eight
# are not unique.
if under=$(git rev-parse -q --verify HEAD~1) && [ "$(git log -1 --format=%s HEAD)" = "drive: $unit merged ${under:0:8}" ]; then
    integration=$under log_commit=$head
fi
short=${integration:0:8}
state=$out/integrate/$integration

# remote_tip_of <remote>: what that remote's main is.
remote_tip_of() {
    local listed
    listed=$(git ls-remote --heads "$1" refs/heads/main) || die "$1 cannot be read: nothing is done"
    [ -n "$listed" ] || die "$1 has no main"
    printf '%s\n' "${listed%%[[:space:]]*}"
}
# Each remote is looked at by itself: a run that stopped between the two pushes finds the merge on
# origin and not yet on github.
remote_main=$(remote_tip_of origin)
github_main=$(remote_tip_of github)
pushing=no pushing_github=no
{ [ "$remote_main" != "$integration" ] && [ "$remote_main" != "$log_commit" ]; } && pushing=yes
{ [ "$github_main" != "$integration" ] && [ "$github_main" != "$log_commit" ]; } && pushing_github=yes

# main's CI so far, before anything of this merge: a commit not pushed to both yet owes no run.
runs_tip=$integration
{ [ "$pushing" = no ] && [ "$pushing_github" = no ]; } || runs_tip=$integration^
"$scripts/main-runs.sh" "$runs_tip" || true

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
    harness integrate log-commit "$project_state" "$state/log-line" "$mode" "$unit" "$short" "$integration" "$log_commit" \
        || die "$head is named as the log commit of $short but is not what this command commits: nothing is done"
fi

# Whether the merge is logged already, which merge it is, the review its count runs from. The count is
# main's history, read once by the harness: it refuses a log or history that does not read, a code commit
# before this one that lacks its record (a run that stopped after its push left one), an exemption that
# names no finding of its review, and only then a counted merge when the review is due.
cadence=$(harness integrate cadence "$project_state" "$mode" "$unit" "$integration" "$review_fix")
read -r logged count review <<< "$cadence"

# behind <remote> <its main>: it holds the merge, its log commit, or a commit the merge is built on.
behind() {
    [ "$2" = "$integration" ] || [ "$2" = "$log_commit" ] \
        || { git cat-file -e "$2^{commit}" 2> /dev/null && git merge-base --is-ancestor "$2" "$integration"; } \
        || die "$1's main $2 is not $short, nor behind it, nor its log commit"
}
behind origin "$remote_main"
behind github "$github_main"

# Being on origin is no proof of anything: a push made by hand was neither judged nor gated. Only this
# command's own record, written before it first pushed the commit, says it was.
judge=no
{ [ "$pushing" = no ] && [ -f "$state/gate" ]; } || judge=yes

# What goes out to a remote is the merge's whole ancestry, not the diff that was classified: the merge is
# one commit on one parent, and what the remote lacks below it is commits of records alone. github is
# asked too: a code commit below the merge that it lacks would get no run of its own.
if [ "$judge" = yes ]; then
    harness integrate ancestry "$integration" "$remote_main" origin || die "$short goes nowhere: nothing is done"
fi
if [ "$pushing_github" = yes ]; then
    harness integrate ancestry "$integration" "$github_main" github || die "$short goes nowhere: nothing is done"
fi

# The tip this run integrates, the first run's when there was one (the harness refuses a branch whose
# tips differ or are nowhere, another run's checkpoint, and a tip that moved).
checkpoint=$state/checkpoint
tip=$(harness integrate tip "$checkpoint" "$short" "$unit" "$branch" "$mode")

# The merge's gate, before main is pushed: a code merge goes out only when its code has passed.
if [ "$mode" != records ] && [ "$judge" = yes ]; then
    judge_gate "$integration" "$short goes nowhere"
fi

# A hook that is missing, not executable or passed over (core.hooksPath) lets every push through, and
# what push_main asks of it is heard by no one: the guard is seen to be there before the first push.
mise run hooks --check pre-push \
    || die "the guard before every push is not in place (above): nothing is pushed; \`mise run hooks pre-push\` installs it"

# ---- the checks hold: from here on state is written
mkdir -p "$state"
harness integrate checkpoint "$checkpoint" "$unit" "$branch" "$mode" "$tip"

# ---- 2. push, the run's id
# Every push of main goes through the guard, which fails closed on a host where it is not configured.
push_main() { MORK_PRE_PUSH_REQUIRED=1 git push --quiet "$1" "$2:refs/heads/main"; }
# The record of the judgements (the run reused, if any), whole or not at all.
if [ "$judge" = yes ]; then
    printf '%s\n' "$gate_reuse" > "$state/gate.new"
    mv -f "$state/gate.new" "$state/gate"
fi
if [ "$pushing" = yes ]; then
    push_main origin "$integration"
    echo "integrate: pushed main at $short"
fi
if [ "$pushing_github" = yes ]; then
    push_main github "$integration"
    echo "integrate: pushed github's main at $short"
fi
# What origin's main is for the rest of the run; anything else is somebody's push in between.
expected_main=$integration
[ "$remote_main" != "$log_commit" ] || expected_main=$log_commit
assert_origin() {
    local actual
    actual=$(git ls-remote --heads origin refs/heads/main | cut -f1)
    [ "$actual" = "$expected_main" ] || die "origin's main is ${actual:-gone}, not the $expected_main this run left: nothing more is done"
}

# run_of_push: sets ci to what is known of the run of main's push for this commit: its id as
# `unfinished`, or `none seen`. It is not waited for, and how it ends is main-runs.sh's to tell, so
# nothing here depends on GitHub answering. What a first run saw is kept, so a run again that still has
# the record to write writes the same one.
run_of_push() {
    local look deadline left run
    if [ -f "$state/ci" ]; then
        ci=$(< "$state/ci")
        return
    fi
    ci="none seen"
    deadline=$((SECONDS + run_look_seconds))
    for ((look = 1; look <= run_looks; look++)); do
        if [ "$look" != 1 ]; then
            [ $((deadline - SECONDS)) -gt "$run_look_pause" ] || break
            sleep "$run_look_pause"
        fi
        left=$((deadline - SECONDS))
        [ "$left" -gt 0 ] || break
        run=$(timeout "$left" gh run list -R "$ci_repository" --workflow ci.yml --commit "$integration" \
            --branch main --event push --limit 1 --json databaseId --jq '.[].databaseId') || run=""
        if [[ $run =~ ^[0-9]+$ ]]; then
            ci="$run unfinished"
            break
        fi
    done
    printf '%s\n' "$ci" > "$state/ci.new"
    mv -f "$state/ci.new" "$state/ci"
}

ci=""
if [ "$mode" != records ] && [ "$logged" = no ]; then
    run_of_push
    echo "integrate: CI $ci of main at $short is not waited for: \`mise run main-runs\` tells how it ends"
fi

# ---- 3. log
assert_checkout "$head"
assert_origin
if [ "$logged" = no ]; then
    # Kept before it is written, so that a retry knows the change it finds is this command's.
    gate_logged=""
    [ ! -f "$state/gate" ] || gate_logged=$(< "$state/gate")
    harness integrate log-line "$mode" "$unit" "$short" "$ci" "$count" "$review" "$review_fix" "$gate_logged" > "$state/log-line"
    today=$(date +%F)
    harness integrate log-insert "$project_state" "$state/log-line" "$today"
fi
if [ -z "$log_commit" ]; then
    read_tree
    if [ "$tree" = pending ]; then
        git add -- "$project_state"
        git commit --quiet -m "drive: $unit merged $short

Work: $project_id" -- "$project_state"
    fi
    log_commit=$(git rev-parse HEAD)
    # What is pushed below is this commit by its id: only the gated merge's own child that inserts the
    # saved record, so a commit another process made in between is never pushed with it.
    harness integrate log-commit "$project_state" "$state/log-line" "$mode" "$unit" "$short" "$integration" "$log_commit" \
        || die "the log commit $log_commit is not the child of $short inserting the saved record alone (main moved under this run): nothing more is pushed"
fi
assert_checkout "$log_commit"
assert_origin
if [ "$expected_main" != "$log_commit" ]; then
    push_main origin "$log_commit"
    expected_main=$log_commit
    echo "integrate: logged $short and pushed the record"
fi

# ---- 4. prune the branch, 5. prune builds
assert_checkout "$log_commit"
assert_origin
prune_branch
mise run prune-builds --remove

# ---- 6. sizes
# The line names the log commit, the checkout's HEAD: it changes `.work/` alone, so its code is the
# merge's, and main's lines are read by ancestry.
if [ "$mode" != records ] && [ ! -f "$state/sizes" ]; then
    assert_checkout "$log_commit"
    mise run sizes \
        || die "$short is logged and pushed, but its size line is not recorded: run this command again before anything else is committed here"
    : > "$state/sizes"
fi

for item in "${kept[@]}"; do echo "integrate: KEPT $item"; done
harness integrate review-due "$mode" "$count" "$review"
