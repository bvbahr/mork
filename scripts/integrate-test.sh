#!/usr/bin/env bash
# Proves that integrate.sh, run in throwaway clones with a bare repository for origin and stand-ins
# for gh, mise, dp and sleep on PATH:
# - refuses, before it writes a checkpoint, pushes, sizes, prunes or logs anything, a dirty checkout
#   (an untracked file is left as it is), an empty diff, a log it cannot read, a fourth counted
#   merge, a branch whose local and remote tips differ and a branch that is nowhere;
# - pushes main at the merge commit, takes the CI run of main's push, waits 120 s between polls,
#   logs a counted merge, a review fix and a records merge in the lines AGENTS.md's cadence names;
# - is run again after each stop (a failed sizes, a red CI run, a failed log commit, a failed push of
#   the log) to the end, with one size record and one log record, and refuses once the branch's tip
#   moved, whether between runs or during CI;
# - prunes a branch only when its tree is exactly the merge's (not a whitespace's difference, not an
#   extra change), with a clean agent worktree under .claude/worktrees that sorts last, and keeps
#   what it cannot prove, a locked or unclean worktree, an unrelated one and the demo's.
# shellcheck disable=SC2016 # the stand-ins' bodies are scripts, expanded when they run, not here
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
integrate=$here/scripts/integrate.sh
work=$run_dir/integrate-test
failed=0
fail() { echo "integrate-test: $*" >&2; failed=1; }

rm -rf "$work"
mkdir -p "$work/bin"
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@localhost GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@localhost

# The stand-ins keep their calls in $STUB_DIR/calls, one line each.
stub() {
    printf '#!/usr/bin/env bash\n%s\n' "$2" > "$work/bin/$1"
    chmod +x "$work/bin/$1"
}
# gh answers one line of $STUB_DIR/gh.lines a call, the last one over again, after $STUB_DIR/gh.hook, if any.
stub gh 'echo "gh $*" >> "$STUB_DIR/calls"
[ ! -x "$STUB_DIR/gh.hook" ] || "$STUB_DIR/gh.hook"
n=$(cat "$STUB_DIR/gh.count" 2> /dev/null || echo 0)
n=$((n + 1))
echo "$n" > "$STUB_DIR/gh.count"
total=$(wc -l < "$STUB_DIR/gh.lines")
sed -n "$((n < total ? n : total))p" "$STUB_DIR/gh.lines"'
stub mise 'echo "mise $*" >> "$STUB_DIR/calls"
if [ "$*" = "run sizes" ]; then
    [ ! -e "$STUB_DIR/sizes-fails" ] || exit 1
    echo "sizes recorded" >> "$STUB_DIR/calls"
fi'
stub sleep 'echo "sleep $*" >> "$STUB_DIR/calls"'
stub dp 'echo "dp $*" >> "$STUB_DIR/calls"
echo "- 2026-12-16 $4" >> .work/project/U-AAAAAAAAAAAAAAAA-test/STATE.md'

# git fails a `diff --summary` while $STUB_DIR/summary-fails is there, and is git otherwise.
real_git=$(command -v git)
stub git "[[ \" \$* \" != *' --summary '* ]] || [ ! -e \"\$STUB_DIR/summary-fails\" ] || exit 1
exec $real_git \"\$@\""

git_in() { local at=$1; shift; git -C "$at" -c user.name=t -c user.email=t@localhost "$@"; }

# fixture <case> <kind>: the case's clone with main one merge ahead of origin's, the branch task/x
# pushed, and the project log. Kinds: code, records, rename (a code file moved into .work), squash-extra,
# squash-whitespace, empty, dirty, notes (a log followed by a `## Notes` section),
# unreadable (a count record without its CI run), three (three counted merges), no-reset.
fixture() {
    local at=$work/$1 kind=$2 repo=$work/$1/repo state
    state=$repo/.work/project/U-AAAAAAAAAAAAAAAA-test/STATE.md
    mkdir -p "$at"
    : > "$at/calls"
    git init --quiet --bare "$at/origin.git"
    # Origin refuses a push of a log commit while $at/push-fails is there; the repository, a commit
    # while $at/commit-fails is.
    printf '%s\n' '#!/usr/bin/env bash' \
        "while read -r old new ref; do [ ! -e $at/push-fails ] || [[ \$(git log -1 --format=%s \"\$new\" 2> /dev/null) != drive:* ]] || exit 1; done" \
        > "$at/origin.git/hooks/pre-receive"
    chmod +x "$at/origin.git/hooks/pre-receive"
    git init --quiet -b main "$repo"
    printf '%s\n' '#!/usr/bin/env bash' "[ ! -e $at/commit-fails ]" > "$repo/.git/hooks/pre-commit"
    chmod +x "$repo/.git/hooks/pre-commit"
    git -C "$repo" remote add origin "$at/origin.git"
    mkdir -p "$(dirname "$state")"
    printf '%s\n' '/.claude/worktrees/' > "$repo/.gitignore"
    echo base > "$repo/src.txt"
    echo code > "$repo/code.txt"
    {
        printf '%s\n' '# test project' '' '## Log' '- 2026-11-30 drive: old merged deadbeef, CI 1; merge 3 of 3 since the review at 11111111' '- 2026-11-30 drive: older merged, no count at all'
        [ "$kind" = no-reset ] || printf '%s\n' '- 2026-12-01 review 9: merge 0 of 3 since the review at abcdef01' '- 2026-12-02 drive: a merged 01234567, CI 5; merge 1 of 3 since the review at abcdef01'
        case $kind in
            three) printf '%s\n' '- 2026-12-03 drive: b merged 02345678, CI 6; merge 2 of 3 since the review at abcdef01' '- 2026-12-04 drive: c merged 03456789, CI 7; merge 3 of 3 since the review at abcdef01' ;;
            unreadable) printf '%s\n' '- 2026-12-03 drive: b merged 02345678; merge 2 of 3 since the review at abcdef01' ;;
        esac
        printf '%s\n' '- 2026-12-05 drive: d merged 04567890 (review-fix merge, not counted)'
        [ "$kind" != notes ] || printf '%s\n' '' '## Notes' '- 2026-12-06 an old note'
    } > "$state"
    git_in "$repo" add --all
    git_in "$repo" commit --quiet -m base
    git_in "$repo" push --quiet origin main
    git_in "$repo" switch --quiet -c task/x
    case $kind in
        records) echo note > "$repo/.work/note.md" ;;
        rename) git_in "$repo" mv code.txt .work/code.txt ;;
        *) printf 'changed\n' > "$repo/src.txt" ;;
    esac
    git_in "$repo" add --all
    git_in "$repo" commit --quiet -m "the branch"
    git_in "$repo" push --quiet origin task/x
    git_in "$repo" switch --quiet main
    if [ "$kind" = empty ]; then
        git_in "$repo" commit --quiet --allow-empty -m "merge"
    else
        git_in "$repo" merge --squash task/x > /dev/null
        [ "$kind" != squash-extra ] || echo more > "$repo/extra.txt"
        [ "$kind" != squash-whitespace ] || printf 'changed \n' > "$repo/src.txt"
        git_in "$repo" add --all
        git_in "$repo" commit --quiet -m "merge"
    fi
    [ "$kind" != dirty ] || echo stray > "$repo/stray.txt"
    printf '%s\n' '' '321 in_progress ' '321 completed success' > "$at/gh.lines"
}

# run <case> <args>...: integrate.sh in the case's clone; its status and output are $status, $output.
run() {
    local at=$work/$1
    shift
    status=0
    output=$(cd "$at/repo" && STUB_DIR=$at MORK_OUT=$at/out PATH=$work/bin:$PATH "$integrate" "$@" 2>&1) || status=$?
}
calls() { grep -c -- "$2" "$work/$1/calls" 2> /dev/null || true; }
origin_main() { git -C "$work/$1/origin.git" rev-parse main; }
head_of() { git -C "$work/$1/repo" rev-parse "${2:-HEAD}"; }
state_file() { printf '%s\n' "$work/$1/repo/.work/project/U-AAAAAAAAAAAAAAAA-test/STATE.md"; }
log_of() { cat "$(state_file "$1")"; }
branch_in() { git -C "$work/$1/$2" rev-parse -q --verify refs/heads/task/x > /dev/null; }

# ends_whole <case> <log records wanted>: the run ended with its one log commit pushed.
ends_whole() {
    local case=$1 records=$2
    [ "$status" = 0 ] || fail "$case: failed ($status): $output"
    [ "$(origin_main "$case")" = "$(head_of "$case")" ] || fail "$case: origin's main is not the log commit"
    [ "$(git -C "$work/$case/repo" status --porcelain --untracked-files=all | wc -l)" = 0 ] || fail "$case: the checkout is not clean"
    [ "$(grep -c "drive: u merged" "$(state_file "$case")")" = "$records" ] || fail "$case: the log has not $records records of the merge"
}

# refused <case> <what the output holds> <args>...: nothing pushed, nothing logged, the head kept.
refused() {
    local case=$1 holds=$2 head pushed logged
    shift 2
    head=$(head_of "$case")
    pushed=$(origin_main "$case")
    logged=$(calls "$case" 'dp ')
    run "$case" "$@"
    [ "$status" != 0 ] || fail "$case: it did not refuse"
    [[ $output == *"$holds"* ]] || fail "$case: it did not say '$holds': $output"
    [ "$(head_of "$case")" = "$head" ] || fail "$case: it committed"
    [ "$(origin_main "$case")" = "$pushed" ] || fail "$case: it pushed"
    [ "$(calls "$case" 'dp ')" = "$logged" ] || fail "$case: it wrote a log line"
}
# refused_early <case> <what the output holds> <args>...: and it wrote no checkpoint, ran no size, CI or
# prune, and moved neither the branch locally nor on origin.
refused_early() {
    local case=$1 local_tip remote_tip
    local_tip=$(git -C "$work/$case/repo" rev-parse -q --verify refs/heads/task/x || true)
    remote_tip=$(git -C "$work/$case/origin.git" rev-parse -q --verify refs/heads/task/x || true)
    refused "$@"
    [ ! -e "$work/$case/out/integrate" ] || fail "$case: it left a checkpoint"
    [ "$(calls "$case" 'mise run')" = 0 ] || fail "$case: it ran sizes or a prune"
    [ "$(calls "$case" 'gh ')" = 0 ] || fail "$case: it asked CI"
    [ "$(git -C "$work/$case/repo" rev-parse -q --verify refs/heads/task/x || true)" = "$local_tip" ] || fail "$case: it moved the local branch"
    [ "$(git -C "$work/$case/origin.git" rev-parse -q --verify refs/heads/task/x || true)" = "$remote_tip" ] || fail "$case: it moved the remote branch"
}

# --- a counted code merge, its branch squashed whole, its agent worktree clean, the demo's detached
fixture code code
mkdir -p "$work/code/repo/.claude/worktrees"
git_in "$work/code/repo" worktree add --quiet "$work/code/repo/.claude/worktrees/agent-x" task/x
git_in "$work/code/repo" worktree add --quiet --detach "$work/code/repo/.claude/worktrees/demo"
merge=$(head_of code)
short=${merge:0:8}
run code u task/x
ends_whole code 1
[ "$(head_of code HEAD~1)" = "$merge" ] || fail "code: the log is not committed on the merge"
[[ $(log_of code) == *"drive: u merged $short, CI 321; merge 2 of 3 since the review at abcdef01"* ]] || fail "code: log line wrong: $(log_of code)"
[ "$(calls code 'sizes recorded')" = 1 ] || fail "code: sizes ran $(calls code 'sizes recorded') times"
[ "$(calls code 'mise run prune-builds --remove')" = 1 ] || fail "code: builds were not pruned"
[ "$(calls code 'sleep 120')" = 2 ] || fail "code: it did not wait 120 s between the polls"
[ "$(calls code 'sleep ')" = 2 ] || fail "code: it slept other than 120 s"
for asked in "--commit $merge " "--event push" "--workflow ci.yml" "--branch main" "-R bvbahr/mork"; do
    grep -q -- "$asked" "$work/code/calls" || fail "code: gh was not asked '$asked'"
done
! branch_in code repo || fail "code: the local branch is kept"
! git -C "$work/code/origin.git" rev-parse -q --verify refs/heads/task/x > /dev/null || fail "code: the remote branch is kept"
[ ! -e "$work/code/repo/.claude/worktrees/agent-x" ] || fail "code: the agent worktree is kept"
[ -d "$work/code/repo/.claude/worktrees/demo" ] || fail "code: the demo worktree was removed"
[[ $output != *KEPT* ]] || fail "code: it kept something: $output"
# Again at the same commit: nothing is written twice.
head=$(head_of code)
run code u task/x
[ "$status" = 0 ] || fail "code again: failed ($status): $output"
[ "$(head_of code)" = "$head" ] || fail "code again: it committed"
[ "$(grep -c "drive: u merged $short" "$(state_file code)")" = 1 ] || fail "code again: the log line is written twice"
[ "$(calls code 'sizes recorded')" = 1 ] || fail "code again: sizes ran again"
# Another branch or mode for the same commit is no retry.
refused code "was integrated before" u task/y
refused code "is named as the log commit" u task/x --review-fix

# --- a clean agent worktree that sorts last, with no demo beside it, goes with its branch
fixture last code
mkdir -p "$work/last/repo/.claude/worktrees"
git_in "$work/last/repo" worktree add --quiet "$work/last/repo/.claude/worktrees/agent-z" task/x
run last u task/x
ends_whole last 1
[ ! -e "$work/last/repo/.claude/worktrees/agent-z" ] || fail "last: the last worktree is kept"
! branch_in last repo || fail "last: the branch is kept"
! git -C "$work/last/origin.git" rev-parse -q --verify refs/heads/task/x > /dev/null || fail "last: the remote branch is kept"
[[ $output != *KEPT* ]] || fail "last: it kept something: $output"

# --- a records merge: no size, no CI
fixture records records
short=$(head_of records | cut -c1-8)
run records u task/x
ends_whole records 1
[[ $(log_of records) == *"drive: u merged $short (records)"* ]] || fail "records: log line wrong: $(log_of records)"
[ "$(calls records 'mise run sizes')" = 0 ] || fail "records: sizes ran"
[ "$(calls records 'gh ')" = 0 ] || fail "records: CI was asked for"

# --- a review fix: CI named, not counted, and allowed when the review is due
fixture fix three
run fix u task/x --review-fix
ends_whole fix 1
[[ $(log_of fix) == *", CI 321 (review-fix, not counted)"* ]] || fail "fix: log line wrong: $(log_of fix)"
[[ $output != *"REVIEW DUE"* ]] || fail "fix: it said the review is due"
# Its history is read too.
fixture fix-unreadable unreadable
refused_early fix-unreadable "not readable" u task/x --review-fix

# --- the third counted merge says the review is due; a fourth is refused
fixture due code
sed -i 's/merge 1 of 3 since the review at abcdef01/merge 1 of 3 since the review at abcdef01\n- 2026-12-03 drive: b merged 02345678, CI 6; merge 2 of 3 since the review at abcdef01/' "$(state_file due)"
git_in "$work/due/repo" commit --quiet --amend -a -m merge
run due u task/x
ends_whole due 1
[[ $output == *"REVIEW DUE"* ]] || fail "due: it did not say the review is due: $output"
fixture three three
refused_early three "perform the overarching review" u task/x

# --- the refusals, each before anything is written
fixture dirty dirty
refused_early dirty "not clean" u task/x
[ "$(cat "$work/dirty/repo/stray.txt")" = stray ] || fail "dirty: the untracked file was touched"
[ "$(git -C "$work/dirty/repo" stash list | wc -l)" = 0 ] || fail "dirty: it stashed"
fixture empty empty
refused_early empty "changes nothing" u task/x
fixture unreadable unreadable
refused_early unreadable "not readable" u task/x
fixture no-reset no-reset
refused_early no-reset "not readable" u task/x
fixture remote-differs code
git_in "$work/remote-differs/repo" switch --quiet task/x
echo local > "$work/remote-differs/repo/src.txt"
git_in "$work/remote-differs/repo" commit --quiet -am unpushed
git_in "$work/remote-differs/repo" switch --quiet main
refused_early remote-differs "tip differs" u task/x
fixture nowhere code
git_in "$work/nowhere/repo" branch -D task/x > /dev/null
git -C "$work/nowhere/origin.git" update-ref -d refs/heads/task/x
refused_early nowhere "neither this checkout nor origin" u task/x
fixture ahead code
git_in "$work/ahead/repo" push --quiet origin HEAD:refs/heads/main
git_in "$work/ahead/repo" commit --quiet --allow-empty -m "later"
git_in "$work/ahead/repo" push --quiet origin HEAD:refs/heads/main
git_in "$work/ahead/repo" reset --quiet --hard HEAD~1
refused_early ahead "origin's main" u task/x

# --- recovery: a failed sizes, then a red CI run, then the run again with the tip unmoved
fixture retry code
: > "$work/retry/sizes-fails"
run retry u task/x
[ "$status" != 0 ] || fail "retry: a failed sizes did not stop it"
[ "$(origin_main retry)" = "$(head_of retry)" ] || fail "retry: main was not pushed before sizes"
[ "$(calls retry 'dp ')" = 0 ] || fail "retry: it logged before sizes"
rm -f "$work/retry/sizes-fails"
printf '%s\n' '321 completed failure' > "$work/retry/gh.lines"
rm -f "$work/retry/gh.count"
run retry u task/x
[[ $status != 0 && $output == *"ended failure"* ]] || fail "retry: it did not stop on a red run: $output"
[ "$(calls retry 'dp ')" = 0 ] || fail "retry: it logged on a red run"
branch_in retry repo || fail "retry: it pruned the branch on a red run"
printf '%s\n' '321 completed success' > "$work/retry/gh.lines"
rm -f "$work/retry/gh.count"
run retry u task/x
ends_whole retry 1
[ "$(calls retry 'sizes recorded')" = 1 ] || fail "retry: sizes recorded $(calls retry 'sizes recorded') times"
[ "$(calls retry 'dp ')" = 1 ] || fail "retry: the log was written $(calls retry 'dp ') times"
! branch_in retry repo || fail "retry: the branch is kept after the run that finished"

# --- a branch whose tip moves between runs, or during CI, is not pruned and nothing is logged
fixture moved code
: > "$work/moved/sizes-fails"
run moved u task/x
rm -f "$work/moved/sizes-fails"
git_in "$work/moved/repo" switch --quiet task/x
echo later > "$work/moved/repo/src.txt"
git_in "$work/moved/repo" commit --quiet -am later
git_in "$work/moved/repo" push --quiet origin task/x
git_in "$work/moved/repo" switch --quiet main
refused moved "since the first run" u task/x
fixture during code
printf '%s\n' '#!/usr/bin/env bash' \
    "git -C $work/during/origin.git update-ref refs/heads/task/x \$(git -C $work/during/origin.git commit-tree -p task/x -m later \$(git -C $work/during/origin.git rev-parse task/x^{tree}))" \
    "rm $work/during/gh.hook" > "$work/during/gh.hook"
chmod +x "$work/during/gh.hook"
run during u task/x
[[ $status != 0 && $output == *"moved since the first run"* ]] || fail "during: it did not stop on the moved tip: $output"
branch_in during repo || fail "during: the local branch was deleted"
git -C "$work/during/origin.git" rev-parse -q --verify refs/heads/task/x > /dev/null || fail "during: the remote branch was deleted"
[ "$(calls during 'dp ')" = 0 ] || fail "during: it logged"
# Origin's main advancing during CI stops it before it prunes or logs.
fixture ahead-ci code
printf '%s\n' '#!/usr/bin/env bash' \
    "git -C $work/ahead-ci/origin.git update-ref refs/heads/main \$(git -C $work/ahead-ci/origin.git commit-tree -p main -m other \$(git -C $work/ahead-ci/origin.git rev-parse main^{tree}))" \
    "rm $work/ahead-ci/gh.hook" > "$work/ahead-ci/gh.hook"
chmod +x "$work/ahead-ci/gh.hook"
run ahead-ci u task/x
[[ $status != 0 && $output == *"origin's main is"* ]] || fail "ahead-ci: it did not stop on origin's moved main: $output"
branch_in ahead-ci repo || fail "ahead-ci: the local branch was deleted"
git -C "$work/ahead-ci/origin.git" rev-parse -q --verify refs/heads/task/x > /dev/null || fail "ahead-ci: the remote branch was deleted"
[ "$(calls ahead-ci 'dp ')" = 0 ] || fail "ahead-ci: it logged"

# --- a failed log commit is finished by the run again, without a second record; so is a failed push
fixture hook code
: > "$work/hook/commit-fails"
run hook u task/x
[ "$status" != 0 ] || fail "hook: a failing commit did not stop it"
[ "$(calls hook 'dp ')" = 1 ] || fail "hook: the log was not written once"
rm -f "$work/hook/commit-fails"
echo stray > "$work/hook/repo/stray.txt"
refused hook "not clean" u task/x
rm -f "$work/hook/repo/stray.txt"
run hook u task/x
ends_whole hook 1
[ "$(calls hook 'dp ')" = 1 ] || fail "hook: the retry wrote the log again"
fixture push code
: > "$work/push/push-fails"
run push u task/x
[ "$status" != 0 ] || fail "push: a refused push did not stop it"
[ "$(origin_main push)" != "$(head_of push)" ] || fail "push: origin took the log commit"
rm -f "$work/push/push-fails"
run push u task/x
ends_whole push 1
[ "$(calls push 'dp ')" = 1 ] || fail "push: the retry wrote the log again"

# --- what it cannot prove is kept and reported, the merge logged
fixture extra squash-extra
run extra u task/x
ends_whole extra 1
[[ $output == *"KEPT branch task/x"* ]] || fail "extra: the kept branch is not reported: $output"
branch_in extra repo || fail "extra: the local branch was deleted"
git -C "$work/extra/origin.git" rev-parse -q --verify refs/heads/task/x > /dev/null || fail "extra: the remote branch was deleted"
# A whitespace-only difference is not the branch's change, whatever a patch id says.
fixture space squash-whitespace
run space u task/x
ends_whole space 1
[[ $output == *"KEPT branch task/x"* ]] || fail "space: the whitespace's difference was proved: $output"
branch_in space repo || fail "space: the local branch was deleted"

# --- a locked, an unclean, an unrelated worktree, and the demo's with the branch out, keep the branch
for blocker in locked dirty-tree unrelated sibling demo; do
    fixture "$blocker" code
    mkdir -p "$work/$blocker/repo/.claude/worktrees"
    case $blocker in
        unrelated) at=$work/$blocker/unrelated-checkout ;;
        sibling) at=$work/$blocker/repo/.claude/worktrees/other ;;
        demo) at=$work/$blocker/repo/.claude/worktrees/demo ;;
        *) at=$work/$blocker/repo/.claude/worktrees/agent-x ;;
    esac
    git_in "$work/$blocker/repo" worktree add --quiet "$at" task/x
    [ "$blocker" != locked ] || git_in "$work/$blocker/repo" worktree lock "$at"
    [ "$blocker" != dirty-tree ] || echo stray > "$at/stray.txt"
    run "$blocker" u task/x
    ends_whole "$blocker" 1
    [[ $output == *"KEPT worktree"* ]] || fail "$blocker: the kept worktree is not reported: $output"
    [ -d "$at" ] || fail "$blocker: the worktree was removed"
    branch_in "$blocker" repo || fail "$blocker: the branch was deleted"
    git -C "$work/$blocker/origin.git" rev-parse -q --verify refs/heads/task/x > /dev/null || fail "$blocker: the remote branch was deleted"
done

# An agent worktree whose path holds a newline is removed whole.
fixture newline code
mkdir -p "$work/newline/repo/.claude/worktrees"
at=$work/newline/repo/.claude/worktrees/agent-a$'\n'b
git_in "$work/newline/repo" worktree add --quiet "$at" task/x
run newline u task/x
ends_whole newline 1
[ ! -e "$at" ] || fail "newline: the worktree with a newline in its path is kept"
! branch_in newline repo || fail "newline: the branch is kept"

# --- a code file moved into .work/ is code, not records
fixture rename rename
run rename u task/x
ends_whole rename 1
[[ $output == *"is a counted merge"* ]] || fail "rename: it was not taken for code: $output"
[ "$(calls rename 'sizes recorded')" = 1 ] || fail "rename: its sizes were not recorded"

# --- the failed log commit's retry takes only the one insertion it wrote
fixture pending-delete code
: > "$work/pending-delete/commit-fails"
run pending-delete u task/x
rm -f "$work/pending-delete/commit-fails"
grep -v "older merged" "$(state_file pending-delete)" > "$work/pending-delete/state.new"
cp "$work/pending-delete/state.new" "$(state_file pending-delete)"
refused pending-delete "not clean" u task/x

# --- nor does it take a mode change, an empty checkpoint, or a record outside the Log
fixture pending-mode code
: > "$work/pending-mode/commit-fails"
run pending-mode u task/x
rm -f "$work/pending-mode/commit-fails"
chmod +x "$(state_file pending-mode)"
refused pending-mode "not clean" u task/x
fixture pending-empty code
: > "$work/pending-empty/commit-fails"
run pending-empty u task/x
rm -f "$work/pending-empty/commit-fails"
: > "$work/pending-empty/out/integrate/$(head_of pending-empty)/log-line"
grep -v "older merged" "$(state_file pending-empty)" > "$work/pending-empty/state.new"
cp "$work/pending-empty/state.new" "$(state_file pending-empty)"
refused pending-empty "not clean" u task/x
fixture pending-summary code
: > "$work/pending-summary/commit-fails"
run pending-summary u task/x
rm -f "$work/pending-summary/commit-fails"
: > "$work/pending-summary/summary-fails"
refused pending-summary "not clean" u task/x
fixture pending-notes notes
merge=$(head_of pending-notes)
record="drive: u merged ${merge:0:8}, CI 321; merge 2 of 3 since the review at abcdef01"
mkdir -p "$work/pending-notes/out/integrate/$merge"
printf '%s\n' "$record" > "$work/pending-notes/out/integrate/$merge/log-line"
printf '%s\n' "- 2026-12-16 $record" >> "$(state_file pending-notes)"
refused pending-notes "not clean" u task/x
[ "$(calls pending-notes 'mise run')" = 0 ] || fail "pending-notes: it ran sizes or a prune"

# --- a commit with the log commit's subject is taken for it only if it is exactly the record's insertion
for fake in fake-extra fake-missing; do
    fixture "$fake" code
    merge=$(head_of "$fake")
    short=${merge:0:8}
    record="drive: u merged $short, CI 321; merge 2 of 3 since the review at abcdef01"
    mkdir -p "$work/$fake/out/integrate/$merge"
    printf '%s\n' "$record" > "$work/$fake/out/integrate/$merge/log-line"
    grep -v "older merged" "$(state_file "$fake")" > "$work/$fake/state.new"
    [ "$fake" = fake-missing ] || printf '%s\n' "- 2026-12-16 $record" >> "$work/$fake/state.new"
    cp "$work/$fake/state.new" "$(state_file "$fake")"
    git_in "$work/$fake/repo" commit --quiet -a -m "drive: u merged $short"
    refused "$fake" "is named as the log commit" u task/x
    [ ! -e "$work/$fake/out/integrate/$merge/checkpoint" ] || fail "$fake: it left a checkpoint"
    [ "$(calls "$fake" 'mise run')" = 0 ] || fail "$fake: it ran sizes or a prune"
done
# the exact insertion, under the right subject, but in another section of the log's file
fixture fake-notes notes
merge=$(head_of fake-notes)
record="drive: u merged ${merge:0:8}, CI 321; merge 2 of 3 since the review at abcdef01"
mkdir -p "$work/fake-notes/out/integrate/$merge"
printf '%s\n' "$record" > "$work/fake-notes/out/integrate/$merge/log-line"
printf '%s\n' "- 2026-12-16 $record" >> "$(state_file fake-notes)"
git_in "$work/fake-notes/repo" commit --quiet -a -m "drive: u merged ${merge:0:8}"
refused fake-notes "is named as the log commit" u task/x
[ ! -e "$work/fake-notes/out/integrate/$merge/checkpoint" ] || fail "fake-notes: it left a checkpoint"
[ "$(calls fake-notes 'mise run')" = 0 ] || fail "fake-notes: it ran sizes or a prune"

[ "$failed" = 0 ] || exit 1
echo "integrate-test: ok"
