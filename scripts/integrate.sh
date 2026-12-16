#!/usr/bin/env bash
# The lead's obligations after the squash merge of a unit's branch is committed on main (`mise run
# integrate <unit> <branch> [--review-fix]`, AGENTS.md's Drive, `integrate` and `cadence`), run
# from the main checkout as one command so none depends on memory. The integration commit is HEAD.
#   1. check: main is checked out, clean (untracked files too, which are never touched), and at the
#      integration commit; origin's main is not ahead of it; the merge's diff against its first
#      parent is not empty (records when it changes only `.work/`, code otherwise); the project log
#      reads (integrate-log.sh) and, for a counted merge, the review is not due; the branch's local
#      and remote tips are one. Nothing is written until all of that holds;
#   2. push: main at that commit, before any other commit; for code `mise run sizes`, then the
#      `ci.yml` run of main's push for that commit, polled every 120 s until it is green;
#   3. prune the branch (integrate-prune.sh): only when its tip is unmoved since the first run and its
#      changes are exactly the integration commit's, with its agent worktrees first; what is kept is
#      reported;
#   4. prune builds: `mise run prune-builds --remove`;
#   5. log: one record on the project unit (integrate-log.sh), committed and that commit pushed;
#   6. review due: after the third counted merge it says so, and a fourth is refused until the
#      lead has performed the review and logged its reset record.
# It never forces: the pushes are plain, the remote branch is deleted only against its expected
# SHA, no worktree is removed that is dirty, locked, the demo's or not an agent's. A run that stops
# is run again at the same commit: its checkpoint (the commit's full SHA in the build folder, with the
# unit, branch, mode and the branch's tip) must agree, the records it wrote are not written twice, and
# a log record written but not committed is committed as it is.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/integrate-log.sh"
. "$(dirname "$0")/integrate-prune.sh"

# The repository whose Actions run ci.yml (AGENTS.md, Drive, ci).
ci_repository=bvbahr/mork
ci_poll_seconds=120
ci_poll_limit=30

usage="usage: integrate.sh <unit> <branch> [--review-fix]"
die() { echo "integrate: $*" >&2; exit 1; }

unit="" branch="" review_fix=no
for argument in "$@"; do
    case $argument in
        --review-fix) review_fix=yes ;;
        -*) die "$usage" ;;
        *)
            if [ -z "$unit" ]; then unit=$argument
            elif [ -z "$branch" ]; then branch=$argument
            else die "$usage"
            fi
            ;;
    esac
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

# log_insertion <base> [<commit>]: the record of the one dated line, inside the `## Log` section, that
# the working tree (or the commit) inserts into the project's STATE.md against the base, as the whole
# change: no other file, no deletion, no second line, no mode change. Fails otherwise.
log_insertion() {
    local range=("$1") stat summary patch added line hunk='(^|'$'\n'')@@ -[0-9]+(,0)? \+([0-9]+)(,1)? @@'
    [ -z "${2:-}" ] || range+=("$2")
    stat=$(git diff --numstat --no-renames "${range[@]}") || return 1
    [ "$stat" = "$(printf '1\t0\t%s' "$project_state")" ] || return 1
    summary=$(git diff --summary --no-renames "${range[@]}") || return 1
    [ -z "$summary" ] || return 1
    patch=$(git diff --no-renames -U0 "${range[@]}") || return 1
    [[ $patch =~ $hunk ]] || return 1
    line=${BASH_REMATCH[3]}
    added=$(grep -E '^\+[^+]' <<< "$patch") || return 1
    [[ $added =~ ^\+-\ [0-9]{4}-[0-9]{2}-[0-9]{2}\ (.+)$ ]] || return 1
    if [ -n "${2:-}" ]; then
        [ "$(git show "$2:$project_state" | log_section_of "$line")" = "## Log" ] || return 1
    else
        [ "$(log_section_of "$line" < "$project_state")" = "## Log" ] || return 1
    fi
    printf '%s\n' "${BASH_REMATCH[1]}"
}

# read_tree: sets tree to "clean", to "pending" when the only change is the one log record this command
# wrote and did not commit, else to "dirty". The status is asked for untracked files too, and a
# failure of it is a failure of the command (a command substitution would lose it).
read_tree() {
    local changes record
    changes=$(git status --porcelain --untracked-files=all) || die "git status failed"
    tree=dirty
    if [ -z "$changes" ]; then
        tree=clean
    elif [ -f "$state/log-line" ] && { [ "$changes" = " M $project_state" ] || [ "$changes" = "M  $project_state" ]; }; then
        record=$(log_insertion HEAD) || record=""
        [ -n "$record" ] && [ "$record" = "$(< "$state/log-line")" ] && tree=pending
        return 0
    fi
}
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
git rev-parse -q --verify "$integration^" > /dev/null || die "$short has no parent: nothing to diff"
# Renames are not followed: a file moved into .work/ is a code file gone.
changed_list=$(mktemp)
remove_on_exit "$changed_list"
git diff --no-renames --name-only -z "$integration^" "$integration" > "$changed_list" || die "git diff of $short failed"
mapfile -d '' -t changed < "$changed_list"
[ "${#changed[@]}" -gt 0 ] || die "$short changes nothing against its first parent"
kind=records
for path in "${changed[@]}"; do
    case $path in .work/*) ;; *) kind=code ;; esac
done
case $kind:$review_fix in
    records:*) mode=records ;;
    code:yes) mode="review-fix" ;;
    code:no) mode=counted ;;
esac
echo "integrate: $short is a $mode merge"

# A commit taken for this command's own log commit is that, whole: it inserts, as its only change,
# the record this command saved, and the record completes this merge.
if [ -n "$log_commit" ]; then
    record=$(log_insertion HEAD~1 HEAD) && log_completes "$record" "$mode" "$unit" "$short" \
        && [ -f "$state/log-line" ] && [ "$record" = "$(< "$state/log-line")" ] \
        || die "$head is named as the log commit of $short but is not what this command commits: nothing is done"
fi

history=$(log_history "$project_state") || die "the project log is not readable; fix it, then run again"
read -r counted review <<< "$history"
logged=no
! log_completed "$project_state" "$mode" "$unit" "$short" || logged=yes
if [ "$logged" = no ] && [ "$mode" = counted ] && [ "$counted" -ge "$log_review_every" ]; then
    die "$counted of $log_review_every merges since the review at $review: perform the overarching review and log its reset record before another counted merge"
fi

remote_main=$(git ls-remote --heads origin refs/heads/main | cut -f1)
[ -n "$remote_main" ] || die "origin has no main"
if [ "$remote_main" != "$integration" ] && [ "$remote_main" != "$log_commit" ] \
    && ! { git cat-file -e "$remote_main^{commit}" 2> /dev/null && git merge-base --is-ancestor "$remote_main" "$integration"; }; then
    die "origin's main $remote_main is not $short, nor behind it, nor its log commit"
fi

read_tips || die "origin's refs cannot be read"
if [ -n "$local_tip" ] && [ -n "$remote_tip" ] && [ "$local_tip" != "$remote_tip" ]; then
    die "$branch's tip differs: local $local_tip, remote $remote_tip"
fi
tip=${local_tip:-$remote_tip}
checkpoint=$state/checkpoint
if [ -f "$checkpoint" ]; then
    mapfile -t recorded < "$checkpoint"
    [ "${recorded[0]}" = "$unit" ] && [ "${recorded[1]}" = "$branch" ] && [ "${recorded[2]}" = "$mode" ] \
        || die "$short was integrated before as ${recorded[0]}, ${recorded[1]}, ${recorded[2]}: not as $unit, $branch, $mode"
    tip=${recorded[3]}
    tips_unmoved || die "$branch's tip moved since the first run: it was $tip, it is local ${local_tip:-none}, remote ${remote_tip:-none}"
else
    [ -n "$tip" ] || die "$branch is on neither this checkout nor origin"
fi

# ---- the checks hold: from here on state is written
mkdir -p "$state"
[ -f "$checkpoint" ] || printf '%s\n' "$unit" "$branch" "$mode" "$tip" > "$checkpoint"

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

# ci_run: the id of the ci.yml run main's push left for the integration commit, once it is green.
ci_run() {
    local attempt run status conclusion
    for ((attempt = 0; attempt < ci_poll_limit; attempt++)); do
        run="" status="" conclusion=""
        read -r run status conclusion < <(gh run list -R "$ci_repository" --workflow ci.yml --commit "$integration" \
            --branch main --event push --limit 1 --json databaseId,status,conclusion \
            --jq '.[] | "\(.databaseId) \(.status) \(.conclusion)"') || true
        if [ -n "$run" ] && [ "$status" = completed ]; then
            [ "$conclusion" = success ] || die "CI run $run of main at $short ended $conclusion"
            printf '%s\n' "$run"
            return 0
        fi
        sleep "$ci_poll_seconds"
    done
    die "no finished ci.yml run of main's push at $short after $ci_poll_limit polls ${ci_poll_seconds} s apart"
}

ci=""
if [ "$mode" != records ] && [ "$logged" = no ]; then
    assert_checkout "$head"
    if [ ! -f "$state/sizes" ]; then
        mise run sizes
        : > "$state/sizes"
    fi
    ci=$(ci_run)
    echo "integrate: CI run $ci of main at $short is green"
fi

# ---- 3. prune the branch, 4. prune builds
assert_checkout "$head"
assert_origin
prune_branch
mise run prune-builds --remove

# ---- 5. log
assert_checkout "$head"
assert_origin
if [ "$logged" = no ]; then
    counted=$((counted + 1))
    # Kept before it is written, so that a retry knows the change it finds is this command's.
    log_line "$mode" "$unit" "$short" "$ci" "$counted" "$review" > "$state/log-line"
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
if [ "$mode" = counted ] && [ "$counted" -ge "$log_review_every" ]; then
    echo "integrate: REVIEW DUE: $log_review_every merges since the review at $review; perform the overarching review and log its reset record before another counted merge"
fi
