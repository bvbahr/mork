#!/usr/bin/env bash
# Proves that integrate.sh, run in throwaway clones with a bare repository for origin and stand-ins
# for gh, mise, dp and sleep on PATH, does what only real git can show: pushes, pruning, protecting
# worktrees, and finishing after an interruption. What it reads and judges (the log's records and
# counts, what a patch inserts, the worktrees' listing, CI's state) is the harness's, and its cases
# are the Rust tests of tools/harness/src/integrate. Here:
# - it refuses, before it writes a checkpoint, pushes, sizes, prunes or logs anything, a dirty
#   checkout (an untracked file is left as it is), an empty diff, a log that does not read (a review
#   fix too, one whose finding is past the review's count), a fourth counted merge, a code commit of
#   main with no record (a run that stopped after its push), a branch whose local and remote tips
#   differ, a branch that is nowhere, and a commit that only looks like its own log commit;
# - pushes a code merge only on --local-gate, or on --reuse-ci with a green run of the branch whose
#   tested commit has the merge's tree (the run and tree are in the log line, through a run again too),
#   and refuses neither flag, both, another tree, and a missing, red, unfinished or unknown run;
# - pushes only the ancestry it classified: a merge with a second parent, or a code commit unpublished
#   beneath it, is refused by name (a records-only prefix, and a retry of a push made, pass), and a
#   recovery record that is an unnamed review-fix exemption answers for no code commit;
# - finishes when the other session pushed commits of records on top of main meanwhile (during CI, or
#   between runs, once or again): the log commit goes on top of them, alone, and is the only commit it
#   pushes; a code commit on top is refused by name, whenever it comes;
# - runs every git, the checks' and the commit's, on the checkout's own index, whatever index the
#   caller's environment names;
# - pushes main at the merge commit, takes the CI run of main's push, waits 120 s between polls,
#   logs a counted merge, a review fix and a records merge in the lines AGENTS.md's cadence names;
# - is run again after each stop (a failed sizes, a red CI run, a failed log commit, a failed push of
#   the log) to the end, with one size record and one log record, and refuses once the branch's tip
#   moved, whether between runs or during CI;
# - it prunes a branch only when its merge into the squash's parent is exactly the squash's tree (not
#   a whitespace's difference, not an extra change, not the parent itself), with a clean agent
#   worktree under .claude/worktrees that sorts last, and keeps what it cannot prove, a locked or
#   unclean worktree, an unrelated one and the demo's.
# shellcheck disable=SC2016 # the stand-ins' bodies are scripts, expanded when they run, not here
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
integrate=$here/scripts/integrate.sh
work=$run_dir/integrate-test
failed=0
fail() { echo "integrate-test: $*" >&2; failed=1; }

# The harness reads the records and judges, as it does for the command (tools/harness/src/integrate); the
# suite builds it before this step, a run by hand builds it here.
if [ -z "${MORK_HARNESS:-}" ]; then
    cargo build --quiet --manifest-path "$here/Cargo.toml" --target-dir "$cargo_dir" -p mork-harness
    MORK_HARNESS=$cargo_dir/debug/mork-harness
fi
export MORK_HARNESS
# Each of the thousands of processes a run starts searches PATH for its command; the run's PATH holds
# only the folders of the tools it uses, a long one costs more than the rest of a call.
tool_path=""
for tool in bash git cp grep sed sha256sum; do
    tool_dir=$(dirname "$(command -v "$tool")")
    case :$tool_path: in *:"$tool_dir":*) ;; *) tool_path=${tool_path:+$tool_path:}$tool_dir ;; esac
done
PATH=$tool_path

rm -rf "$work"
mkdir -p "$work/bin"
# No automatic maintenance: every commit and push of every throwaway repository would start a `git maintenance`.
# (A file, not GIT_CONFIG_COUNT: integrate.sh clears the variables that name the repository's own configuration.)
printf '%s\n' '[maintenance]' '	auto = false' > "$work/gitconfig"
export GIT_CONFIG_GLOBAL=$work/gitconfig
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@localhost GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@localhost

# The stand-ins keep their calls in $STUB_DIR/calls, one line each.
stub() {
    printf '#!%s\n%s\n' "$BASH" "$2" > "$work/bin/$1"
    chmod +x "$work/bin/$1"
}
# gh answers one line of $STUB_DIR/gh.lines a call, the last one over again, after $STUB_DIR/gh.hook, if any.
stub gh 'echo "gh $*" >> "$STUB_DIR/calls"
if [[ " $* " == *" --event workflow_dispatch "* ]]; then
    # The runs of the branch are $STUB_DIR/gh.branch, one `<run> <commit> <status> <conclusion>` a line.
    cat "$STUB_DIR/gh.branch" 2> /dev/null || true
    exit 0
fi
[ ! -x "$STUB_DIR/gh.hook" ] || "$STUB_DIR/gh.hook"
n=0
[ ! -f "$STUB_DIR/gh.count" ] || read -r n < "$STUB_DIR/gh.count"
n=$((n + 1))
echo "$n" > "$STUB_DIR/gh.count"
mapfile -t lines < "$STUB_DIR/gh.lines"
echo "${lines[$(((n < ${#lines[@]} ? n : ${#lines[@]}) - 1))]}"'
stub mise 'echo "mise $*" >> "$STUB_DIR/calls"
if [ "$*" = "run sizes" ]; then
    [ ! -e "$STUB_DIR/sizes-fails" ] || exit 1
    echo "sizes recorded" >> "$STUB_DIR/calls"
fi'
stub sleep 'echo "sleep $*" >> "$STUB_DIR/calls"'
stub dp 'echo "dp $*" >> "$STUB_DIR/calls"
[ ! -x "$STUB_DIR/dp.hook" ] || "$STUB_DIR/dp.hook"
[ -e "$STUB_DIR/dp.written" ] || echo "- 2026-12-16 $4" >> .work/project/U-AAAAAAAAAAAAAAAA-test/STATE.md'

# The other session: `other-session <case folder> <path> [<line>]` pushes a commit that adds a line to <path> in
# the case's origin's main, from a clone of its own (a commit under .work/ is records, any other is code).
stub other-session 'dir=$1/other-session
git clone --quiet --branch main "$1/origin.git" "$dir"
mkdir -p "$dir/$(dirname "$2")"
echo "${3:-other}" >> "$dir/$2"
git -C "$dir" add --all
git -C "$dir" commit --quiet -m "the other session: $2"
git -C "$dir" push --quiet origin HEAD:refs/heads/main
rm -rf "$dir"'
# other_session <case> <path> [-in-run [<line>]]: the push, or with -in-run a gh.hook that makes it on CI's first poll.
other_session() {
    if [ "${3:-}" = -in-run ]; then
        printf '%s\n' '#!/usr/bin/env bash' "$work/bin/other-session $work/$1 $2 ${4:+\"$4\"}" "rm $work/$1/gh.hook" > "$work/$1/gh.hook"
        chmod +x "$work/$1/gh.hook"
    else
        "$work/bin/other-session" "$work/$1" "$2"
    fi
}

git_in() { local at=$1; shift; git -C "$at" -c user.name=t -c user.email=t@localhost "$@"; }

# build_fixture <kind> <folder>: a clone with main one merge ahead of origin's, the branch task/x
# pushed, and the project log, in <folder>. Kinds: code, records, rename (a code file moved into
# .work), squash-extra, squash-whitespace, empty, dirty, two and three (two and three counted merges
# since the review, one in the others).
build_fixture() {
    local kind=$1 at=$2 repo=$2/repo state
    state=$repo/.work/project/U-AAAAAAAAAAAAAAAA-test/STATE.md
    mkdir -p "$at"
    git init --quiet --bare "$at/origin.git"
    # Origin refuses a push of a log commit while $STUB_DIR/push-fails is there; the repository, a
    # commit while $STUB_DIR/commit-fails is.
    printf '%s\n' "#!$BASH" \
        'while read -r old new ref; do [ ! -e "${STUB_DIR:-/nonexistent}/push-fails" ] || [[ $(git log -1 --format=%s "$new" 2> /dev/null) != drive:* ]] || exit 1; done' \
        > "$at/origin.git/hooks/pre-receive"
    chmod +x "$at/origin.git/hooks/pre-receive"
    git init --quiet -b main "$repo"
    printf '%s\n' "#!$BASH" '[ ! -e "${STUB_DIR:-/nonexistent}/commit-fails" ]' > "$repo/.git/hooks/pre-commit"
    chmod +x "$repo/.git/hooks/pre-commit"
    git -C "$repo" remote add origin "$at/origin.git"
    mkdir -p "$(dirname "$state")"
    printf '%s\n' '/.claude/worktrees/' > "$repo/.gitignore"
    echo base > "$repo/src.txt"
    echo code > "$repo/code.txt"
    # The review's commit, the same one in every fixture (fixed dates), which the log's reset names: main's
    # history runs from it.
    git_in "$repo" add --all
    GIT_AUTHOR_DATE="2026-12-01T00:00:00Z" GIT_COMMITTER_DATE="2026-12-01T00:00:00Z" git_in "$repo" commit --quiet -m review
    review=$(git -C "$repo" rev-parse --short=8 HEAD)
    # The counted merges since the review are real commits of main (the count is main's history), as many as
    # the kind says, each logged by the records-only commit after them.
    local prior=1 i prior_short
    case $kind in two) prior=2 ;; three) prior=3 ;; esac
    {
        printf '%s\n' '# test project' '' '## Log' '- 2026-11-30 drive: old merged deadbeef, CI 1; merge 3 of 3 since the review at 11111111' '- 2026-11-30 drive: older merged, no count at all'
        printf '%s\n' "- 2026-12-01 review 9: 1 must, 2 should; the count restarts here, merge 0 of 3 since the review at $review"
        for i in $(seq 1 "$prior"); do
            echo "p$i" > "$repo/p$i.txt"
            git_in "$repo" add "p$i.txt"
            git_in "$repo" commit --quiet -m "prior merge $i"
            prior_short=$(git -C "$repo" rev-parse --short=8 HEAD)
            printf '%s\n' "- 2026-12-0$((i + 1)) drive: p$i merged $prior_short, CI $((i + 4)); merge $i of 3 since the review at $review"
        done
        printf '%s\n' '- 2026-12-05 drive: d merged 04567890 (review-fix merge, not counted)'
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
}

# copy_case <template> <case>: the case's own copy of a folder, its origin the copy's.
copy_case() {
    cp -a "$1" "$work/$2"
    git -C "$work/$2/repo" remote set-url origin "$work/$2/origin.git"
}
# fixture <case> <kind>: the case's copy of the kind's clone, built once, with the stand-ins' state.
fixture() {
    local at=$work/$1 kind=$2 template=$work/templates/$2
    [ -d "$template" ] || build_fixture "$kind" "$template"
    copy_case "$template" "$1"
    : > "$at/calls"
    printf '%s\n' '' '321 in_progress ' '321 completed success' > "$at/gh.lines"
}
# stopped <case> <kind> <flag>: the case's copy of a clone of the kind where the first run was stopped
# by the flag (a file in the stand-ins' folder: sizes-fails, commit-fails, push-fails), with the flag
# lifted. The stopped run is made once for all the cases that start from it.
stopped() {
    local template=templates/$2.$3
    if [ ! -d "$work/$template" ]; then
        fixture "$template" "$2"
        : > "$work/$template/$3"
        run "$template" u task/x
        [ "$status" != 0 ] || fail "$template: the run was not stopped"
        rm -f "$work/$template/$3"
    fi
    copy_case "$work/$template" "$1"
}

# The flag every run states for the merge's tests, as the lead's runs do; the gate cases change it.
gate_args=(--local-gate)
# run <case> <args>...: integrate.sh in the case's clone, then the gate flags; its status and output are $status, $output.
run() {
    local at=$work/$1
    shift
    status=0
    output=$(
        cd "$at/repo"
        [ -z "${alt_index:-}" ] || export GIT_INDEX_FILE=$alt_index
        STUB_DIR=$at MORK_OUT=$at/out PATH=$work/bin:$PATH "$integrate" "$@" "${gate_args[@]}" 2>&1
    ) || status=$?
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
# The other session pushes records on top of the merge while CI runs: the log goes on top of them, and
# they are not pushed as the run's own (origin has them, as it had them before the log).
other_session code .work/other.md -in-run
run code u task/x
ends_whole code 1
[ "$(head_of code HEAD~2)" = "$merge" ] || fail "code: the log is not committed on the other session's records on the merge"
[ "$(git -C "$work/code/repo" log -1 --format=%s HEAD~1)" = "the other session: .work/other.md" ] || fail "code: the other session's commit is not under the log"
[ "$(git -C "$work/code/repo" rev-list --count "$merge..HEAD")" = 2 ] || fail "code: the log commit is not the run's one commit"
[[ $(log_of code) == *"drive: u merged $short, CI 321; merge 2 of 3 since the review at $review"* ]] || fail "code: log line wrong: $(log_of code)"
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
# Again at the same commit, with more records on origin's main past the log: nothing is written twice,
# and nothing is committed or pushed.
other_session code .work/more.md
head=$(head_of code)
pushed=$(origin_main code)
run code u task/x
[ "$(origin_main code)" = "$pushed" ] || fail "code again: it pushed"
[ "$status" = 0 ] || fail "code again: failed ($status): $output"
[ "$(head_of code)" = "$head" ] || fail "code again: it committed"
[ "$(grep -c "drive: u merged $short" "$(state_file code)")" = 1 ] || fail "code again: the log line is written twice"
[ "$(calls code 'sizes recorded')" = 1 ] || fail "code again: sizes ran again"
# Another branch or mode for the same commit is no retry.
refused code "was integrated before" u task/y
refused code "is named as the log commit" u task/x --review-fix 9:1

# --- clean agent worktrees go with their branch: the one that sorts last, with no demo beside it, and
# one whose path holds a newline; the merge is a code file moved into .work/, which is code, not records
fixture last rename
mkdir -p "$work/last/repo/.claude/worktrees"
git_in "$work/last/repo" worktree add --quiet "$work/last/repo/.claude/worktrees/agent-a"$'\n'b task/x
git_in "$work/last/repo" worktree add --quiet --force "$work/last/repo/.claude/worktrees/agent-z" task/x
run last u task/x
ends_whole last 1
[[ $output == *"is a counted merge"* ]] || fail "last: the moved file was not taken for code: $output"
[ "$(calls last 'sizes recorded')" = 1 ] || fail "last: its sizes were not recorded"
[ ! -e "$work/last/repo/.claude/worktrees/agent-z" ] || fail "last: the last worktree is kept"
[ ! -e "$work/last/repo/.claude/worktrees/agent-a"$'\n'b ] || fail "last: the worktree with a newline in its path is kept"
! branch_in last repo || fail "last: the branch is kept"
! git -C "$work/last/origin.git" rev-parse -q --verify refs/heads/task/x > /dev/null || fail "last: the remote branch is kept"
[[ $output != *KEPT* ]] || fail "last: it kept something: $output"

# --- a records merge: no size, no CI; run under a caller's index, which is none of the run's
fixture records records
short=$(head_of records | cut -c1-8)
alt_index=$work/records/alt-index
run records u task/x
alt_index=""
ends_whole records 1
[[ $(log_of records) == *"drive: u merged $short (records)"* ]] || fail "records: log line wrong: $(log_of records)"
[ "$(calls records 'mise run sizes')" = 0 ] || fail "records: sizes ran"
[ "$(calls records 'gh ')" = 0 ] || fail "records: CI was asked for"

# --- a review fix: CI and the review and finding it repairs named, not counted, and allowed when the
# review is due
fixture fix three
# The other session logged the merge itself, red, on top of it, while CI ran: the run takes that in before it
# prunes anything, keeps the branch, writes no second record, commits and pushes nothing of its own, and fails.
other_session fix .work/project/U-AAAAAAAAAAAAAAAA-test/STATE.md -in-run \
    "- 2026-12-16 drive: u merged $(head_of fix | cut -c1-8), CI 321 failure (review-fix 9:1, not counted)"
run fix u task/x --review-fix 9:1
[[ $status != 0 && $output == *"did not end green"* ]] || fail "fix: a red record of the other session did not stop it: $output"
[ "$(origin_main fix)" = "$(head_of fix)" ] || fail "fix: main is not origin's"
[ "$(git -C "$work/fix/repo" status --porcelain --untracked-files=all | wc -l)" = 0 ] || fail "fix: the checkout is not clean"
[ "$(calls fix 'dp ')" = 0 ] || fail "fix: it wrote a record beside the one origin has"
[ "$(git -C "$work/fix/repo" log -1 --format=%s)" = "the other session: .work/project/U-AAAAAAAAAAAAAAAA-test/STATE.md" ] || fail "fix: main is not the other session's commit"
branch_in fix repo || fail "fix: the branch of a red merge was pruned"
git -C "$work/fix/origin.git" rev-parse -q --verify refs/heads/task/x > /dev/null || fail "fix: the remote branch of a red merge was pruned"
[ "$(calls fix 'mise run prune-builds')" = 0 ] || fail "fix: it pruned builds after a red record"
[[ $(log_of fix) == *", CI 321 failure (review-fix 9:1, not counted)"* ]] || fail "fix: log line wrong: $(log_of fix)"
[[ $output != *"REVIEW DUE"* ]] || fail "fix: it said the review is due"
# An exemption that names no review and finding, or a review the log has no record of, is refused before
# anything is written: it would otherwise let a counted merge drop out of the review's count.
fixture unnamed three
refused_early unnamed "names the review and the finding it repairs" u task/x --review-fix
refused_early unnamed "names the review and the finding it repairs" u task/x --review-fix ""
refused_early unnamed "names the review and the finding it repairs" u task/x --review-fix fix
refused_early unnamed "names the review and the finding it repairs" u task/x --review-fix 9:0
refused_early unnamed "has no reset record" u task/x --review-fix 77:1
# A finding past the review's own count (the reset record's '1 must, 2 should') is no repair either.
refused_early unnamed "review 9 has 3 findings, not 4" u task/x --review-fix 9:4
refused_early unnamed "review 9 has 3 findings, not 999" u task/x --review-fix 9:999

# --- the third counted merge says the review is due; a fourth is refused
fixture due two
# The other session logged the merge itself, green, while CI ran: it is taken in, not logged twice.
other_session due .work/project/U-AAAAAAAAAAAAAAAA-test/STATE.md -in-run \
    "- 2026-12-16 drive: u merged $(head_of due | cut -c1-8), CI 321; merge 3 of 3 since the review at $review"
run due u task/x
ends_whole due 1
[ "$(calls due 'dp ')" = 0 ] || fail "due: it wrote a record beside the one origin has"
! branch_in due repo || fail "due: the branch of a green merge is kept"
[[ $output == *"REVIEW DUE"* ]] || fail "due: it did not say the review is due: $output"
fixture three three
refused_early three "perform the overarching review" u task/x
# The history is said before the limit is: three counted merges and then a direct commit no record
# answers for is refused by naming that commit, not by the review.
fixture direct three
git_in "$work/direct/repo" reset --quiet --hard HEAD~1
echo direct > "$work/direct/repo/direct.txt"
git_in "$work/direct/repo" add --all
git_in "$work/direct/repo" commit --quiet -m "a direct commit"
direct_short=$(head_of direct | cut -c1-8)
git_in "$work/direct/repo" merge --squash task/x > /dev/null
git_in "$work/direct/repo" commit --quiet -am "merge"
refused_early direct "$direct_short: drive: <unit> merged $direct_short, CI none unfinished; merge 4 of 3" u task/x
[[ $output != *"perform the overarching review"* ]] || fail "direct: the review hid the unlogged commit: $output"
# A supplied exemption is held to its review in every path: a retry of a review fix logged already, and a
# records merge.
fixture again three
run again u task/x --review-fix 9:1
ends_whole again 1
refused again "review 9 has 3 findings, not 99" u task/x --review-fix 9:99
fixture notes records
refused_early notes "review 9 has 3 findings, not 99" u task/x --review-fix 9:99
# A log that does not read is refused, a review fix too, before anything is written.
fixture unreadable code
sed -i '/review 9: 1 must/d' "$(state_file unreadable)"
git_in "$work/unreadable/repo" commit --quiet --amend -a -m merge
refused_early unreadable "not readable" u task/x
refused_early unreadable "not readable" u task/x --review-fix 9:1

# --- the refusals, each before anything is written
fixture dirty dirty
refused_early dirty "not clean" u task/x
[ "$(cat "$work/dirty/repo/stray.txt")" = stray ] || fail "dirty: the untracked file was touched"
[ "$(git -C "$work/dirty/repo" stash list | wc -l)" = 0 ] || fail "dirty: it stashed"
fixture empty empty
refused_early empty "changes nothing" u task/x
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
echo later > "$work/ahead/repo/later.txt"
git_in "$work/ahead/repo" add later.txt
git_in "$work/ahead/repo" commit --quiet -m "later"
later=$(head_of ahead)
git_in "$work/ahead/repo" push --quiet origin HEAD:refs/heads/main
git_in "$work/ahead/repo" reset --quiet --hard HEAD~1
# A replacement ref in the checkout that makes that code commit look like a commit that changes nothing is
# not looked at: it is refused all the same.
git_in "$work/ahead/repo" replace "$later" "$(git -C "$work/ahead/repo" commit-tree -p HEAD -m later 'HEAD^{tree}')"
[ "$(git -C "$work/ahead/repo" diff --name-only "$later^" "$later")" = "" ] || fail "ahead: the replacement does not hide the change"
refused_early ahead "by commit ${later:0:8}, which changes later.txt" u task/x

# --- recovery: a failed sizes, then a red CI run, then the run again with the tip unmoved
stopped retry code sizes-fails
[ "$(origin_main retry)" = "$(head_of retry)" ] || fail "retry: main was not pushed before sizes"
[ "$(calls retry 'dp ')" = 0 ] || fail "retry: it logged before sizes"
# A red run is a counted merge all the same: pushed, so logged with its run and outcome, its log commit
# pushed, its branch kept for the repair and the command failed; run again it writes nothing twice.
red_short=$(head_of retry | cut -c1-8)
printf '%s\n' '321 completed failure' > "$work/retry/gh.lines"
rm -f "$work/retry/gh.count"
run retry u task/x
[[ $status != 0 && $output == *"did not end green (321 failure)"* ]] || fail "retry: it did not fail on a red run: $output"
[[ $(log_of retry) == *"drive: u merged $red_short, CI 321 failure; merge 2 of 3 since the review at $review"* ]] || fail "retry: the red run is not a counted record: $(log_of retry)"
[ "$(origin_main retry)" = "$(head_of retry)" ] || fail "retry: the red run's log commit is not pushed"
[ "$(git -C "$work/retry/repo" status --porcelain --untracked-files=all | wc -l)" = 0 ] || fail "retry: the checkout is not clean after the red run"
branch_in retry repo || fail "retry: it pruned the branch of a red run"
[ "$(calls retry 'mise run prune-builds')" = 0 ] || fail "retry: it pruned builds after a red run"
run retry u task/x
[[ $status != 0 && $output == *"did not end green"* ]] || fail "retry: run again, the red merge passed: $output"
[ "$(calls retry 'dp ')" = 1 ] || fail "retry: the red run's log was written $(calls retry 'dp ') times"
[ "$(calls retry 'sizes recorded')" = 1 ] || fail "retry: sizes recorded $(calls retry 'sizes recorded') times"
# Its repair is a merge of its own, the third counted one, beside the red one; a green run finishes it.
git_in "$work/retry/repo" switch --quiet -c task/y
echo repair > "$work/retry/repo/src.txt"
git_in "$work/retry/repo" commit --quiet -am "the repair"
git_in "$work/retry/repo" push --quiet origin task/y
git_in "$work/retry/repo" switch --quiet main
git_in "$work/retry/repo" merge --squash task/y > /dev/null
git_in "$work/retry/repo" commit --quiet -am "merge the repair"
repair_short=$(head_of retry | cut -c1-8)
printf '%s\n' '322 completed success' > "$work/retry/gh.lines"
rm -f "$work/retry/gh.count"
run retry u task/y
ends_whole retry 2
[[ $(log_of retry) == *"drive: u merged $red_short, CI 321 failure; merge 2 of 3 since the review at $review"* ]] || fail "retry: the repair erased the red record: $(log_of retry)"
[[ $(log_of retry) == *"drive: u merged $repair_short, CI 322; merge 3 of 3 since the review at $review"* ]] || fail "retry: the repair is not the third counted merge: $(log_of retry)"
[[ $output == *"REVIEW DUE"* ]] || fail "retry: the third counted merge did not say the review is due: $output"
! git -C "$work/retry/repo" rev-parse -q --verify refs/heads/task/y > /dev/null || fail "retry: the repair's branch is kept after the run that finished"

# --- a run that stopped after its push (sizes failed) left a code commit on main with no record. The next
# merge is refused before anything is written, whatever either run's checkpoint says, naming that commit
# and the record that logs it; once the record is committed below the merge, the merge goes through.
stopped crashed code sizes-fails
crashed=$(head_of crashed)
crashed_short=${crashed:0:8}
git_in "$work/crashed/repo" switch --quiet -c task/y
echo next > "$work/crashed/repo/src.txt"
git_in "$work/crashed/repo" commit --quiet -am "the next branch"
git_in "$work/crashed/repo" push --quiet origin task/y
git_in "$work/crashed/repo" switch --quiet main
git_in "$work/crashed/repo" merge --squash task/y > /dev/null
git_in "$work/crashed/repo" commit --quiet -am "merge the next"
crashed_missing="$crashed_short: drive: <unit> merged $crashed_short, CI none unfinished; merge 2 of 3 since the review at $review"
refused crashed "$crashed_missing" u task/y
[ ! -e "$work/crashed/out/integrate/$(head_of crashed)" ] || fail "crashed: it left a checkpoint"
[ "$(calls crashed 'sizes recorded')" = 0 ] || fail "crashed: it ran sizes"
[[ $output != *"git reset"* ]] || fail "crashed: the refusal advises a repair: $output"
# The lead's repair, a fixture step: the pending merge set aside, the record committed on main, the merge
# made again. A recovery by either unnamed exemption of older reviews answers for nothing and is refused
# the same, with nothing written; only a counted (or named) record goes through.
crashed_base=$(head_of crashed HEAD~1)
recover_with() {
    git_in "$work/crashed/repo" reset --quiet --hard "$crashed_base"
    echo "- 2026-12-16 $1" >> "$(state_file crashed)"
    git_in "$work/crashed/repo" commit --quiet -am "the missing record"
    git_in "$work/crashed/repo" merge --squash task/y > /dev/null
    git_in "$work/crashed/repo" commit --quiet -am "merge the next"
}
for unnamed in "drive: u merged $crashed_short, CI 321 (review-fix, not counted)" \
    "drive: u merged $crashed_short (review-fix merge, not counted)"; do
    recover_with "$unnamed"
    refused crashed "$crashed_missing" u task/y
    [ ! -e "$work/crashed/out/integrate/$(head_of crashed)" ] || fail "crashed: '$unnamed' left a checkpoint"
    [ "$(calls crashed 'sizes recorded')" = 0 ] || fail "crashed: '$unnamed' let it run sizes"
done
recover_with "drive: u merged $crashed_short, CI 321; merge 2 of 3 since the review at $review"
next_short=$(head_of crashed | cut -c1-8)
run crashed u task/y
ends_whole crashed 2
[[ $(log_of crashed) == *"drive: u merged $next_short, CI 321; merge 3 of 3 since the review at $review"* ]] || fail "crashed: the next merge is not the third: $(log_of crashed)"

# --- a reset record whose commit is only a second parent's lies off main's first-parent history: refused,
# since the walk would otherwise run back to wherever the two met
fixture side code
git_in "$work/side/repo" reset --quiet --hard HEAD~1
git_in "$work/side/repo" switch --quiet -c side "$review"
echo side > "$work/side/repo/side.txt"
git_in "$work/side/repo" add side.txt
git_in "$work/side/repo" commit --quiet -m "the side"
side_short=$(head_of side | cut -c1-8)
git_in "$work/side/repo" switch --quiet main
git_in "$work/side/repo" merge --quiet --no-ff -m "merge side" side
sed -i "s/since the review at $review/since the review at $side_short/" "$(state_file side)"
git_in "$work/side/repo" commit --quiet -am "the reset names the side's commit"
git_in "$work/side/repo" merge --squash task/x > /dev/null
git_in "$work/side/repo" commit --quiet -am "merge"
refused_early side "not on main's first-parent history" u task/x

# --- a branch whose tip moves between runs, or during CI, is not pruned and nothing is logged
stopped moved code sizes-fails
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
# Origin's main advancing by code during CI stops it before it prunes or logs.
fixture ahead-ci code
other_session ahead-ci other.txt -in-run
run ahead-ci u task/x
[[ $status != 0 && $output == *"which changes other.txt"* ]] || fail "ahead-ci: it did not stop on origin's moved main: $output"
branch_in ahead-ci repo || fail "ahead-ci: the local branch was deleted"
git -C "$work/ahead-ci/origin.git" rev-parse -q --verify refs/heads/task/x > /dev/null || fail "ahead-ci: the remote branch was deleted"
[ "$(calls ahead-ci 'dp ')" = 0 ] || fail "ahead-ci: it logged"

# --- a failed log commit is finished by the run again, without a second record; so is a failed push
stopped hook code commit-fails
[ "$(calls hook 'dp ')" = 1 ] || fail "hook: the log was not written once"
echo stray > "$work/hook/repo/stray.txt"
refused hook "not clean" u task/x
rm -f "$work/hook/repo/stray.txt"
# The other session's records come on top while the record waits. The run again takes them in and its commit
# fails once more, now with main at their commit: the run after it is of the same merge (the one it noted),
# commits the record on top of them, and its push is refused. A rewind of origin's main to the merge, after
# the run took the records in, is refused and nothing is pushed. More records come, and a last run commits
# the record on top of those, once, and pushes it. Each time the record is the saved one written again,
# and the log has the one.
hook_merge=$(head_of hook)
other_session hook .work/first.md
first_tip=$(origin_main hook)
: > "$work/hook/commit-fails"
run hook u task/x
[ "$status" != 0 ] || fail "hook: a failed commit after taking in the records did not stop it"
[ "$(head_of hook)" = "$first_tip" ] || fail "hook: main is not the other session's commit after the failed commit"
rm -f "$work/hook/commit-fails"
: > "$work/hook/push-fails"
run hook u task/x
[ "$status" != 0 ] || fail "hook: a refused push did not stop it"
[[ $output != *"changes"* ]] || fail "hook: the other session's commit was taken for the merge: $output"
[ "$(origin_main hook)" != "$(head_of hook)" ] || fail "hook: origin took the log commit"
[ "$(head_of hook HEAD~1)" = "$first_tip" ] || fail "hook: the log commit is not on the other session's records"
rm -f "$work/hook/push-fails"
printf '%s\n' '#!/usr/bin/env bash' "git -C $work/hook/origin.git update-ref refs/heads/main $hook_merge" "rm $work/hook/dp.hook" > "$work/hook/dp.hook"
chmod +x "$work/hook/dp.hook"
run hook u task/x
[[ $status != 0 && $output == *"not forward of it: a rewind"* ]] || fail "hook: a rewind of origin's main was not refused: $output"
[ "$(origin_main hook)" = "$hook_merge" ] || fail "hook: the rewound main was pushed over"
git -C "$work/hook/origin.git" update-ref refs/heads/main "$first_tip"
other_session hook .work/second.md
run hook u task/x
ends_whole hook 1
[ "$(git -C "$work/hook/repo" log -2 --format=%s | tail -1)" = "the other session: .work/second.md" ] || fail "hook: the log commit is not on the latest records"
[ "$(calls hook 'dp ')" = 5 ] || fail "hook: the record was written $(calls hook 'dp ') times, not the first and once for each rebase"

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
# A branch at the squash's parent is no proof of the squash, though the parent is its ancestor.
fixture parent code
parent=$(head_of parent HEAD~1)
git_in "$work/parent/repo" update-ref refs/heads/task/x "$parent"
git -C "$work/parent/origin.git" update-ref refs/heads/task/x "$parent"
run parent u task/x
ends_whole parent 1
[[ $output == *"KEPT branch task/x at $parent"* ]] || fail "parent: the kept branch is not reported: $output"
branch_in parent repo || fail "parent: the local branch was deleted"
git -C "$work/parent/origin.git" rev-parse -q --verify refs/heads/task/x > /dev/null || fail "parent: the remote branch was deleted"

# --- a locked, an unclean, an unrelated worktree, and the demo's with the branch out, keep the branch
# All five hold the branch out at once in one run (a run costs most of the suite's time); each is
# reported by its own line, with its reason, and stays.
fixture blocked code
# An unpublished commit of records beneath the gated squash is a legitimate prefix: it goes out with it.
git_in "$work/blocked/repo" reset --quiet --hard HEAD~1
echo "- 2026-12-16 a note" >> "$(state_file blocked)"
git_in "$work/blocked/repo" commit --quiet -am "a records update"
prefix=$(head_of blocked)
git_in "$work/blocked/repo" merge --squash task/x > /dev/null
git_in "$work/blocked/repo" commit --quiet -m "merge"
under=$work/blocked/repo/.claude/worktrees
mkdir -p "$under"
declare -A blockers=(
    ["$under/agent-locked"]="locked"
    ["$under/agent-unclean"]="not clean"
    ["$work/blocked/unrelated-checkout"]="not an agent's worktree"
    ["$under/other"]="not an agent's worktree"
    ["$under/demo"]="not an agent's worktree"
)
for at in "${!blockers[@]}"; do
    git_in "$work/blocked/repo" worktree add --quiet --force "$at" task/x
done
git_in "$work/blocked/repo" worktree lock "$under/agent-locked"
echo stray > "$under/agent-unclean/stray.txt"
run blocked u task/x
ends_whole blocked 1
git -C "$work/blocked/origin.git" cat-file -e "$prefix^{commit}" || fail "blocked: the records prefix did not go out with the squash"
for at in "${!blockers[@]}"; do
    [[ $output == *"KEPT worktree $at: ${blockers[$at]}"* ]] || fail "blocked: '$at' is not reported as '${blockers[$at]}': $output"
    [ -d "$at" ] || fail "blocked: '$at' was removed"
done
branch_in blocked repo || fail "blocked: the branch was deleted"
git -C "$work/blocked/origin.git" rev-parse -q --verify refs/heads/task/x > /dev/null || fail "blocked: the remote branch was deleted"

# --- a commit with the log commit's subject, that is not the record's insertion alone, is refused
# (the harness's own cases hold what an insertion is; this is that the script asks and obeys)
fixture fake code
merge=$(head_of fake)
short=${merge:0:8}
record="drive: u merged $short, CI 321; merge 2 of 3 since the review at $review"
mkdir -p "$work/fake/out/integrate/$merge"
printf '%s\n' "$record" > "$work/fake/out/integrate/$merge/log-line"
printf '%s\n' "- 2026-12-16 $record" >> "$(state_file fake)"
echo more >> "$work/fake/repo/src.txt"
git_in "$work/fake/repo" commit --quiet -a -m "drive: u merged $short"
refused fake "is named as the log commit" u task/x
[ ! -e "$work/fake/out/integrate/$merge/checkpoint" ] || fail "fake: it left a checkpoint"
[ "$(calls fake 'mise run')" = 0 ] || fail "fake: it ran sizes or a prune"

# --- the merge's tests: a code merge says its local gate passed, or a green run of the branch tested
# its tree; a run of another tree, a red or unfinished one, none, neither flag, or both are refused
# before anything is written
tip_of() { git -C "$work/$1/repo" rev-parse task/x; }
# gate_refused <case> <what the output holds>: refused with no checkpoint, size, prune or push
gate_refused() {
    refused "$1" "$2" u task/x
    [ ! -e "$work/$1/out/integrate" ] || fail "$1: it left a checkpoint"
    [ "$(calls "$1" 'mise run')" = 0 ] || fail "$1: it ran sizes or a prune"
}
fixture reuse code
merge=$(head_of reuse)
short=${merge:0:8}
[ "$(head_of reuse "$merge^{tree}")" = "$(head_of reuse "$(tip_of reuse)^{tree}")" ] || fail "reuse: the fixture's trees differ"
printf '%s\n' "700 $(head_of reuse HEAD~1) completed success" "600 $(tip_of reuse) completed failure" \
    "500 $(tip_of reuse) completed success" "400 $(tip_of reuse) completed success" > "$work/reuse/gh.branch"
gate_args=(--reuse-ci)
run reuse u task/x
ends_whole reuse 1
[[ $output == *"gate: CI run 500 of task/x tested this merge's tree "* ]] || fail "reuse: the output does not name the run and tree: $output"
[[ $(log_of reuse) == *"drive: u merged $short, CI 321, gate: run 500 of the branch, tree "* ]] || fail "reuse: the log line does not name the run: $(log_of reuse)"
[[ $(log_of reuse) == *"; merge 2 of 3 since the review at $review"* ]] || fail "reuse: the merge is not counted: $(log_of reuse)"
[ "$(calls reuse 'sleep 120')" = 2 ] || fail "reuse: main's CI was not polled as for any push"
grep -q -- "--branch task/x --event workflow_dispatch" "$work/reuse/calls" || fail "reuse: gh was not asked for the branch's dispatched runs"
tree=$(git -C "$work/reuse/repo" rev-parse "$merge^{tree}")
[[ $(log_of reuse) == *"tree ${tree:0:12}"* ]] || fail "reuse: the log line does not name the tree"

# the stated gate holds through a run again: the log of the second run still says the reuse
fixture reuse-again code
cp "$work/reuse/gh.branch" "$work/reuse-again/gh.branch"
: > "$work/reuse-again/sizes-fails"
gate_args=(--reuse-ci)
run reuse-again u task/x
[ "$status" != 0 ] || fail "reuse-again: the run was not stopped"
rm -f "$work/reuse-again/sizes-fails"
gate_args=()
run reuse-again u task/x
ends_whole reuse-again 1
[[ $(log_of reuse-again) == *", gate: run 500 of the branch, tree "* ]] || fail "reuse-again: the second run lost the reuse: $(log_of reuse-again)"

# another tree: the squash holds a change the branch's tested tree lacks
fixture other-tree squash-extra
printf '%s\n' "500 $(tip_of other-tree) completed success" > "$work/other-tree/gh.branch"
gate_args=(--reuse-ci)
gate_refused other-tree "the local gate is needed"
# no run, a red one, an unfinished one, a run of a commit git does not hold
# (unfinished: no conclusion; running: a conclusion that is success, which only the status refuses)
for kind in none red unfinished running unknown; do
    fixture "reuse-$kind" code
    case $kind in
        none) : > "$work/reuse-$kind/gh.branch" ;;
        red) echo "500 $(tip_of "reuse-$kind") completed failure" > "$work/reuse-$kind/gh.branch" ;;
        unfinished) echo "500 $(tip_of "reuse-$kind") in_progress " > "$work/reuse-$kind/gh.branch" ;;
        running) echo "500 $(tip_of "reuse-$kind") in_progress success" > "$work/reuse-$kind/gh.branch" ;;
        unknown) echo "500 $(printf 'd%.0s' {1..40}) completed success" > "$work/reuse-$kind/gh.branch" ;;
    esac
    gate_refused "reuse-$kind" "the local gate is needed"
    [[ $output != *"within the newest"* ]] || fail "reuse-$kind: it blamed the search bound for a short list: $output"
done
# a full list of runs, none eligible, says the search was bounded
fixture reuse-full code
for i in $(seq 1 100); do echo "$((1000 + i)) $(tip_of reuse-full) completed failure"; done > "$work/reuse-full/gh.branch"
gate_refused reuse-full "within the newest 100"
# neither flag, both, and a records merge, which owes no tests
gate_args=()
fixture neither code
echo "500 $(tip_of neither) completed success" > "$work/neither/gh.branch"
gate_refused neither "--local-gate"
[ "$(calls neither 'gh ')" = 0 ] || fail "neither: it asked CI"
gate_args=(--local-gate --reuse-ci)
fixture both code
gate_refused both "not both"
gate_args=()
# a code commit another process makes while the log is written is not pushed with it: the log commit
# is the gated merge's own child, or nothing more is pushed
fixture intruder code
merge=$(head_of intruder)
printf '%s\n' "#!$BASH" 'echo intruder > intruder.txt' 'git add intruder.txt' 'git commit --quiet -m intruder' > "$work/intruder/dp.hook"
chmod +x "$work/intruder/dp.hook"
gate_args=(--local-gate)
run intruder u task/x
[ "$status" != 0 ] || fail "intruder: it did not refuse"
[[ $output == *"is not the child of ${merge:0:8}"* ]] || fail "intruder: it did not say so: $output"
[ "$(origin_main intruder)" = "$merge" ] || fail "intruder: origin's main is not the gated merge: $(origin_main intruder)"
[ "$(head_of intruder HEAD~2)" = "$merge" ] || fail "intruder: the fixture's commits are not the intruder over the merge"
! git -C "$work/intruder/origin.git" cat-file -e "$(head_of intruder HEAD~1)^{commit}" 2> /dev/null \
    || fail "intruder: the intruding commit reached origin"
# the same, as a merge commit that is the gated merge's child inserting the saved record alone, whose
# second parent is a code commit: the first-parent diff is the log's, the history it brings is not
fixture intruder-merge code
merge=$(head_of intruder-merge)
state_rel=.work/project/U-AAAAAAAAAAAAAAAA-test/STATE.md
printf '%s\n' "#!$BASH" \
    'head=$(git rev-parse HEAD)' \
    'echo intruder > intruder.txt; git add intruder.txt' \
    'side=$(git commit-tree -p "$head" -m code "$(git write-tree)")' \
    'git rm -q --cached intruder.txt; rm intruder.txt' \
    "echo \"- 2026-12-16 \$(< \"\$MORK_OUT/integrate/\$head/log-line\")\" >> $state_rel" \
    "git add $state_rel" \
    'git reset -q --soft "$(git commit-tree -p "$head" -p "$side" -m "drive: u merged ${head:0:8}" "$(git write-tree)")"' \
    > "$work/intruder-merge/dp.hook"
chmod +x "$work/intruder-merge/dp.hook"
# (the hook has written the record itself, as the commit's own, so the stand-in writes none)
: > "$work/intruder-merge/dp.written"
run intruder-merge u task/x
[ "$status" != 0 ] || fail "intruder-merge: it did not refuse"
[[ $output == *"is not the child of ${merge:0:8}"* ]] || fail "intruder-merge: it did not say so: $output"
[ "$(origin_main intruder-merge)" = "$merge" ] || fail "intruder-merge: origin's main is not the gated merge"
! git -C "$work/intruder-merge/origin.git" cat-file -e "$(head_of intruder-merge HEAD^2)^{commit}" 2> /dev/null \
    || fail "intruder-merge: the second parent reached origin"
gate_args=()

# --- the first push carries the merge's whole ancestry, not the diff that was classified: one commit on
# one parent, over commits of records alone. A refusal leaves origin, the checkpoint, sizes, CI and
# pruning as they were (refused_early), and the history that was refused never reaches origin.
# two_parents <case>: the merge becomes a merge commit of the same tree over its parent and a commit of code.
two_parents() {
    local repo=$work/$1/repo parent tree side
    parent=$(git -C "$repo" rev-parse HEAD~1)
    tree=$(git -C "$repo" rev-parse 'HEAD^{tree}')
    git_in "$repo" switch --quiet -c side "$parent"
    echo side > "$repo/side.txt"
    git_in "$repo" add side.txt
    git_in "$repo" commit --quiet -m "the side"
    side=$(git -C "$repo" rev-parse HEAD)
    git_in "$repo" switch --quiet main
    git_in "$repo" reset --quiet --hard "$(git -C "$repo" commit-tree -p "$parent" -p "$side" -m merge "$tree")"
    side_commit=$side
}
not_on_origin() { ! git -C "$work/$1/origin.git" cat-file -e "$2^{commit}" 2> /dev/null || fail "$1: $3 reached origin"; }

# 1. a records-only merge whose second parent is code: the first-parent diff is records, the history is not
fixture ancestry-records-parent records
two_parents ancestry-records-parent
refused_early ancestry-records-parent "has 2 parents" u task/x
not_on_origin ancestry-records-parent "$side_commit" "the second parent"

# 2. a logged code commit, unpublished, beneath a records-only merge
fixture ancestry-logged-code records
git_in "$work/ancestry-logged-code/repo" reset --quiet --hard HEAD~1
echo unpublished > "$work/ancestry-logged-code/repo/p1.txt"
git_in "$work/ancestry-logged-code/repo" commit --quiet -am "an unpublished code commit"
unpublished=$(head_of ancestry-logged-code)
echo "- 2026-12-16 drive: p merged ${unpublished:0:8}, CI 9; merge 2 of 3 since the review at $review" >> "$(state_file ancestry-logged-code)"
git_in "$work/ancestry-logged-code/repo" commit --quiet -am "its record"
git_in "$work/ancestry-logged-code/repo" merge --squash task/x > /dev/null
git_in "$work/ancestry-logged-code/repo" commit --quiet -m "merge"
refused_early ancestry-logged-code "unpublished commit ${unpublished:0:8} changes p1.txt" u task/x
not_on_origin ancestry-logged-code "$unpublished" "the unpublished code commit"

# 3. (the legitimate records-only prefix beneath a gated squash goes out in the `blocked` run above, which
# is a full run anyway)

# 4. a code squash with a second parent, though its tree is the green branch run's
fixture ancestry-extra-parent code
two_parents ancestry-extra-parent
echo "500 $(tip_of ancestry-extra-parent) completed success" > "$work/ancestry-extra-parent/gh.branch"
[ "$(head_of ancestry-extra-parent 'HEAD^{tree}')" = "$(head_of ancestry-extra-parent "$(tip_of ancestry-extra-parent)^{tree}")" ] \
    || fail "ancestry-extra-parent: the fixture's tree is not the branch's"
gate_args=(--reuse-ci)
refused_early ancestry-extra-parent "has 2 parents" u task/x
not_on_origin ancestry-extra-parent "$side_commit" "the second parent"
gate_args=()

fixture records-ungated records
run records-ungated u task/x
ends_whole records-ungated 1
gate_args=(--local-gate)

[ "$failed" = 0 ] || exit 1
echo "integrate-test: ok"
