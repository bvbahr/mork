#!/usr/bin/env bash
# Proves that integrate.sh, gate.sh and main-runs.sh, run in throwaway clones with bare repositories
# for origin and github and stand-ins for gh, mise and sleep on PATH, do what only real git can show:
# pushes, the gate's note, pruning, protecting worktrees, and finishing after an interruption. What they
# read and judge (the log's records and counts, what a patch inserts, the worktrees' listing, main's CI
# runs, whose code has passed) is the harness's, and its cases are the Rust tests of
# tools/harness/src/integrate. Here:
# - it refuses, before it writes a checkpoint, pushes, sizes, prunes or logs anything, a dirty
#   checkout (an untracked file is left as it is), an empty diff, a log that does not read (a review
#   fix too, one whose finding is past the review's count) or whose last line lacks its newline, a
#   fourth counted merge, a code commit of main with no record (a run that stopped after its push), a
#   branch whose local and remote tips differ, a branch that is nowhere, a github main that is ahead or
#   out of reach, and a commit that only looks like its own log commit; and pushes nothing where the
#   pre-push guard is not installed or core.hooksPath passes it over, on a run again either;
# - `gate` notes the commit that passed, and nothing for a tree that was not clean before or after, a
#   HEAD that moved, or a step that failed;
# - a code merge is pushed only when its code passed: a note of the gate (records that landed since do
#   not count, code does) or, with --reuse-ci, a green run of the branch (the run and tree are in the log
#   line, through a run again too); no note, one of other code, one cut short, another tree, and a
#   missing, red, unfinished or unknown run are refused; `--check` says the same of what is staged; two
#   sessions under the lock on main, the second is refused when the first's code made its gate stale;
# - pushes only the ancestry it classified: a merge with a second parent, or a code commit unpublished
#   beneath it, to origin or to github, is refused by name (a records-only prefix, and a retry of a
#   push made, pass); a merge pushed to origin by hand is judged all the same; and a
#   recovery record that is an unnamed review-fix exemption answers for no code commit;
# - runs every git, the checks' and the commit's, on the checkout's own index, whatever index the
#   caller's environment names;
# - pushes main at the merge commit to origin and then github, through the pre-push guard, waits for no
#   CI run, logs a counted merge, a review fix and a records merge in the lines AGENTS.md's cadence
#   names, and merges a second branch while the first one's run still runs;
# - `main-runs` tells every run since the review that is not green and every code commit without one, an
#   older red run after a newer green one included, goes by the log as committed, counts a run dispatched
#   at a code commit main has none of, fails while one is unfinished or missing or GitHub is
#   out of reach, and `integrate` tells the same at its start and goes on;
# - logs the merge and pushes the record before it prunes, and sizes last, at the log commit; looks a
#   few times for the merge's run, a run listed late included, and goes on with none seen;
# - is run again after each stop (a failed push to github, a log write cut short, which leaves the log
#   as it was, a failed log commit, a failed push of the log, a branch not deleted, a failed prune of
#   the builds, a failed sizes) to the end, with nothing pushed, sized or logged twice and the record's
#   words as the first run had them, and refuses once the branch's tip moved, between runs or during one;
# - it prunes a branch only when its merge into the squash's parent is exactly the squash's tree (not
#   a whitespace's difference, not an extra change, not the parent itself), with a clean agent
#   worktree under .claude/worktrees that sorts last, and keeps what it cannot prove, a locked or
#   unclean worktree, an unrelated one and the demo's.
# shellcheck disable=SC2016 # the stand-ins' bodies are scripts, expanded when they run, not here
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
integrate=$here/scripts/integrate.sh
gate=$here/scripts/gate.sh
main_runs=$here/scripts/main-runs.sh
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
export HOOKS=$here/mise-tasks/hooks
# Each of the thousands of processes a run starts searches PATH for its command; the run's PATH holds
# only the folders of the tools it uses, a long one costs more than the rest of a call.
tool_path=""
for tool in bash git cp date grep sed sha256sum timeout flock mkfifo mktemp mv; do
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
unset MORK_PRE_PUSH_REQUIRED
export GIT_AUTHOR_NAME=t GIT_AUTHOR_EMAIL=t@localhost GIT_COMMITTER_NAME=t GIT_COMMITTER_EMAIL=t@localhost

# The stand-ins keep their calls in $STUB_DIR/calls, one line each.
stub() {
    printf '#!%s\n%s\n' "$BASH" "$2" > "$work/bin/$1"
    chmod +x "$work/bin/$1"
}
# gh lists the runs of the branch ($STUB_DIR/gh.branch, one `<run> <commit> <status> <conclusion>` a
# line), main's runs since a date ($STUB_DIR/gh.main, the same lines; no answer while
# $STUB_DIR/gh.fails is there, which fails every query), the dispatched runs of all branches since a date ($STUB_DIR/gh.dispatched), or the id of the merge's run ($STUB_DIR/gh.run), after
# $STUB_DIR/gh.hook, if any: what happens during a run.
stub gh 'echo "gh $*" >> "$STUB_DIR/calls"
[ ! -e "$STUB_DIR/gh.fails" ] || exit 1
if [[ " $* " == *" --created "* ]]; then
    list=gh.main
    [[ " $* " != *" --event workflow_dispatch "* ]] || list=gh.dispatched
    cat "$STUB_DIR/$list" 2> /dev/null || true
elif [[ " $* " == *" --event workflow_dispatch "* ]]; then
    cat "$STUB_DIR/gh.branch" 2> /dev/null || true
else
    [ ! -x "$STUB_DIR/gh.hook" ] || "$STUB_DIR/gh.hook"
    cat "$STUB_DIR/gh.run" 2> /dev/null || true
fi'
# mise: a step named by $STUB_DIR/<step>-fails fails, and $STUB_DIR/<step>.hook runs during it. sizes
# waits to be let on while $STUB_DIR/sizes-holds is there, saying on a pipe that it does. The check of the
# installed hooks passes, unless $STUB_DIR/hooks-real is there: then the real task answers ($HOOKS).
stub mise 'echo "mise $*" >> "$STUB_DIR/calls"
[ "$2" != hooks ] || [ ! -e "$STUB_DIR/hooks-real" ] || exec "$HOOKS" "${@:3}"
[ ! -e "$STUB_DIR/$2-fails" ] || exit 1
[ ! -x "$STUB_DIR/$2.hook" ] || "$STUB_DIR/$2.hook"
if [ "$*" = "run sizes" ]; then
    if [ -e "$STUB_DIR/sizes-holds" ]; then
        echo held > "$STUB_DIR/held"
        read -r _ < "$STUB_DIR/release"
    fi
    echo "sizes recorded" >> "$STUB_DIR/calls"
fi'
stub sleep 'echo "sleep $*" >> "$STUB_DIR/calls"'
# The harness, around its write of the record: while $STUB_DIR/write-fails is there it can write no byte
# to a file, and is killed as it tries; after it, before the commit, $STUB_DIR/written.hook runs, what
# another process does meanwhile. Only the runs of a case with either go through it.
stub harness-hooked '[ "$1 $2" = "integrate log-insert" ] || exec "$HARNESS_UNHOOKED" "$@"
[ ! -e "$STUB_DIR/write-fails" ] || ulimit -f 0
"$HARNESS_UNHOOKED" "$@" || exit
[ ! -x "$STUB_DIR/written.hook" ] || "$STUB_DIR/written.hook"'

git_in() { local at=$1; shift; git -C "$at" -c user.name=t -c user.email=t@localhost "$@"; }

# note_gate <repository> <commit>: the note gate.sh leaves of a commit that passed.
note_gate() {
    local commit
    commit=$(git -C "$1" rev-parse "$2")
    mkdir -p "$1/.git/mork-gate"
    printf '%s\n' "$commit" > "$1/.git/mork-gate/$commit"
}

# build_fixture <kind> <folder>: a clone with main one merge ahead of origin's and github's, the branch
# task/x pushed and its gate passed, and the project log, in <folder>. Kinds: code, records, rename (a code file moved into
# .work), squash-extra, squash-whitespace, empty, dirty, two and three (two and three counted merges
# since the review, one in the others).
build_fixture() {
    local kind=$1 at=$2 repo=$2/repo state
    state=$repo/.work/project/U-AAAAAAAAAAAAAAAA-test/STATE.md
    mkdir -p "$at"
    git init --quiet --bare "$at/origin.git"
    git init --quiet --bare "$at/github.git"
    # Github refuses a push while $STUB_DIR/github-fails is there.
    printf '%s\n' "#!$BASH" '[ ! -e "${STUB_DIR:-/nonexistent}/github-fails" ]' > "$at/github.git/hooks/pre-receive"
    chmod +x "$at/github.git/hooks/pre-receive"
    # Origin refuses a push of a log commit while $STUB_DIR/push-fails is there, and the deletion of a
    # branch while $STUB_DIR/delete-fails is; the repository, a commit while $STUB_DIR/commit-fails is.
    printf '%s\n' "#!$BASH" \
        'while read -r old new ref; do' \
        '    [ ! -e "${STUB_DIR:-/nonexistent}/push-fails" ] || [[ $(git log -1 --format=%s "$new" 2> /dev/null) != drive:* ]] || exit 1' \
        '    [ ! -e "${STUB_DIR:-/nonexistent}/delete-fails" ] || [[ $new == *[!0]* ]] || exit 1' \
        'done' \
        > "$at/origin.git/hooks/pre-receive"
    chmod +x "$at/origin.git/hooks/pre-receive"
    git init --quiet -b main "$repo"
    printf '%s\n' "#!$BASH" '[ ! -e "${STUB_DIR:-/nonexistent}/commit-fails" ]' > "$repo/.git/hooks/pre-commit"
    chmod +x "$repo/.git/hooks/pre-commit"
    git -C "$repo" remote add origin "$at/origin.git"
    git -C "$repo" remote add github "$at/github.git"
    # Whether the guard would have to be configured for each push of a run's.
    printf '%s\n' "#!$BASH" '[ -n "${STUB_DIR:-}" ] || exit 0' \
        'while read -r _ _ ref _; do echo "pre-push $1 $ref required=${MORK_PRE_PUSH_REQUIRED:-unset}" >> "$STUB_DIR/calls"; done' \
        > "$repo/.git/hooks/pre-push"
    chmod +x "$repo/.git/hooks/pre-push"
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
    git_in "$repo" push --quiet github main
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
    # What the gate passed: the branch's tip, or, where the squash is made to differ from it, the squash.
    case $kind in
        squash-*) note_gate "$repo" HEAD ;;
        *) note_gate "$repo" task/x ;;
    esac
    [ "$kind" != dirty ] || echo stray > "$repo/stray.txt"
}

# copy_case <template> <case>: the case's own copy of a folder, its origin the copy's.
copy_case() {
    [[ $2 == templates/* ]] || echo "$2" >> "$work/ran"
    cp -a "$1" "$work/$2"
    git -C "$work/$2/repo" remote set-url origin "$work/$2/origin.git"
    git -C "$work/$2/repo" remote set-url github "$work/$2/github.git"
}
# fixture <case> <kind>: the case's copy of the kind's clone, with the stand-ins' state.
fixture() {
    local at=$work/$1
    copy_case "$work/templates/$2" "$1"
    : > "$at/calls"
    echo 321 > "$at/gh.run"
}
# stopped <case> <kind> <flag>: the case's copy of a clone of the kind where the first run was stopped
# by the flag (a file in the stand-ins' folder: github-fails, write-fails, commit-fails, push-fails,
# delete-fails, prune-builds-fails, sizes-fails), with the flag lifted. The stopped run is made once for
# all the cases of a group that start from it.
stopped() {
    local template=templates/$group/$2.$3
    if [ ! -d "$work/$template" ]; then
        fixture "$template" "$2"
        : > "$work/$template/$3"
        run "$template" u task/x
        [ "$status" != 0 ] || fail "$template: the run was not stopped"
        rm -f "$work/$template/$3"
    fi
    copy_case "$work/$template" "$1"
}

# The flags each run adds, as --reuse-ci in the cases of a reused run.
gate_args=()
# run_in <case> <folder> <script> <args>...: the script in that folder of the case's, with the stand-ins;
# its status and output are $status, $output.
run_in() {
    local at=$work/$1 folder=$2
    shift 2
    status=0
    output=$(
        cd "$at/$folder"
        [ -z "${alt_index:-}" ] || export GIT_INDEX_FILE=$alt_index
        { [ ! -e "$at/write-fails" ] && [ ! -x "$at/written.hook" ]; } || export HARNESS_UNHOOKED="$MORK_HARNESS" MORK_HARNESS="$work/bin/harness-hooked"
        STUB_DIR=$at MORK_OUT=$at/out PATH=$work/bin:$PATH "$@" 2>&1
    ) || status=$?
}
# run <case> <args>...: integrate.sh in the case's clone, then the gate flags.
run() {
    local case=$1
    shift
    run_in "$case" repo "$integrate" "$@" "${gate_args[@]}"
}
calls() { grep -c -- "$2" "$work/$1/calls" 2> /dev/null || true; }
origin_main() { git -C "$work/$1/origin.git" rev-parse main; }
github_main() { git -C "$work/$1/github.git" rev-parse main; }
# pushes <case> <remote>: how often a run pushed main there with the guard required. That no push went
# without it is looked at once for all the cases, after them.
pushes() { calls "$1" "pre-push $2 refs/heads/main required=1"; }
head_of() { git -C "$work/$1/repo" rev-parse "${2:-HEAD}"; }
state_file() { printf '%s\n' "$work/$1/repo/.work/project/U-AAAAAAAAAAAAAAAA-test/STATE.md"; }
log_of() { cat "$(state_file "$1")"; }
# written <case>: how many records of the case's own merges the project log holds.
written() { grep -c "drive: u merged" "$(state_file "$1")" || true; }
branch_in() { git -C "$work/$1/$2" rev-parse -q --verify refs/heads/task/x > /dev/null; }
# did <case>: how often it recorded sizes and pruned the builds, as `<sizes>/<prunes>`.
did() { echo "$(calls "$1" 'sizes recorded')/$(calls "$1" 'mise run prune-builds --remove')"; }
looks() { calls "$1" 'gh .*--commit'; }

# ends_whole <case> <log records wanted>: the run ended with its one log commit pushed to origin, and
# github at the commit under it, the merge.
ends_whole() {
    local case=$1 records=$2
    [ "$status" = 0 ] || fail "$case: failed ($status): $output"
    [ "$(origin_main "$case")" = "$(head_of "$case")" ] || fail "$case: origin's main is not the log commit"
    [ "$(github_main "$case")" = "$(head_of "$case" HEAD~1)" ] || fail "$case: github's main is not the merge"
    [ "$(git -C "$work/$case/repo" status --porcelain --untracked-files=all | wc -l)" = 0 ] || fail "$case: the checkout is not clean"
    [ "$(written "$case")" = "$records" ] || fail "$case: the log has not $records records of the merge"
}

# refused <case> <what the output holds> <args>...: nothing pushed, nothing logged, the head kept.
refused() {
    local case=$1 holds=$2 head pushed mirrored logged
    shift 2
    head=$(head_of "$case")
    pushed=$(origin_main "$case")
    mirrored=$(github_main "$case")
    logged=$(log_of "$case")
    run "$case" "$@"
    [ "$status" != 0 ] || fail "$case: it did not refuse"
    [[ $output == *"$holds"* ]] || fail "$case: it did not say '$holds': $output"
    [ "$(head_of "$case")" = "$head" ] || fail "$case: it committed"
    [ "$(origin_main "$case")" = "$pushed" ] || fail "$case: it pushed"
    [ "$(github_main "$case")" = "$mirrored" ] || fail "$case: it pushed to github"
    [ "$(log_of "$case")" = "$logged" ] || fail "$case: it wrote a log line"
}
# refused_early <case> <what the output holds> <args>...: and it wrote no checkpoint, ran no size, CI or
# prune, and moved neither the branch locally nor on origin.
refused_early() {
    local case=$1 local_tip remote_tip
    local_tip=$(git -C "$work/$case/repo" rev-parse -q --verify refs/heads/task/x || true)
    remote_tip=$(git -C "$work/$case/origin.git" rev-parse -q --verify refs/heads/task/x || true)
    refused "$@"
    [ ! -e "$work/$case/out/integrate" ] || fail "$case: it left a checkpoint"
    [ "$(calls "$case" 'mise run [^h]')" = 0 ] || fail "$case: it ran sizes or a prune"
    [ "$(calls "$case" 'gh .*--commit')" = 0 ] || fail "$case: it asked for the merge's run"
    [ "$(git -C "$work/$case/repo" rev-parse -q --verify refs/heads/task/x || true)" = "$local_tip" ] || fail "$case: it moved the local branch"
    [ "$(git -C "$work/$case/origin.git" rev-parse -q --verify refs/heads/task/x || true)" = "$remote_tip" ] || fail "$case: it moved the remote branch"
}

# gate_refused <case> <what the output holds> <args>...: refused with no checkpoint, size, prune or push
gate_refused() {
    local case=$1
    refused "$@" u task/x
    [ ! -e "$work/$case/out/integrate" ] || fail "$case: it left a checkpoint"
    [ "$(calls "$case" 'mise run')" = 0 ] || fail "$case: it ran sizes or a prune"
}

# other_lead <case> <path> <line>: another lead's commit on main since the gate, published, with the
# squash made again on top of it.
other_lead() {
    local repo=$work/$1/repo
    git_in "$repo" reset --quiet --hard HEAD~1
    echo "$3" >> "$repo/$2"
    git_in "$repo" add --all
    git_in "$repo" commit --quiet -m "another lead's"
    git_in "$repo" push --quiet origin main
    git_in "$repo" push --quiet github main
    git_in "$repo" merge --squash task/x > /dev/null
    git_in "$repo" commit --quiet -m "merge"
}

tip_of() { git -C "$work/$1/repo" rev-parse task/x; }

# The cases run in groups at once, each group in a shell of its own: a case that needs another's
# folder, template or variables is in its group.

group_merges() {
    # --- a counted code merge, its branch squashed whole, its agent worktree clean, the demo's detached
    fixture code code
    mkdir -p "$work/code/repo/.claude/worktrees"
    git_in "$work/code/repo" worktree add --quiet "$work/code/repo/.claude/worktrees/agent-x" task/x
    git_in "$work/code/repo" worktree add --quiet --detach "$work/code/repo/.claude/worktrees/demo"
    merge=$(head_of code)
    short=${merge:0:8}
    # When the size line is taken, the record is committed and on origin, and the pruning is done.
    printf '%s\n' "#!$BASH" \
        '{ git rev-parse HEAD; git ls-remote --heads origin main task/x | cut -f1; git branch --list task/x
           grep -c "mise run prune-builds" "$STUB_DIR/calls"; } > "$STUB_DIR/at-sizes"' > "$work/code/sizes.hook"
    chmod +x "$work/code/sizes.hook"
    run code u task/x
    ends_whole code 1
    [ "$(cat "$work/code/at-sizes")" = "$(head_of code)"$'\n'"$(head_of code)"$'\n'1 ] \
        || fail "code: sizes were not last, at the pushed log commit: $(cat "$work/code/at-sizes")"
    [ "$(head_of code HEAD~1)" = "$merge" ] || fail "code: the log is not committed on the merge"
    [[ $(log_of code) == *"drive: u merged $short, CI 321 unfinished; merge 2 of 3 since the review at $review"* ]] || fail "code: log line wrong: $(log_of code)"
    [ "$(calls code 'sizes recorded')" = 1 ] || fail "code: sizes ran $(calls code 'sizes recorded') times"
    [ "$(calls code 'mise run prune-builds --remove')" = 1 ] || fail "code: builds were not pruned"
    [ "$(calls code 'sleep ')" = 0 ] || fail "code: it waited for CI"
    [ "$(looks code)" = 1 ] || fail "code: it looked for the run $(looks code) times"
    [ "$(pushes code origin)" = 2 ] || fail "code: origin was pushed to $(pushes code origin) times, not the merge and its log"
    [ "$(pushes code github)" = 1 ] || fail "code: github was pushed to $(pushes code github) times, not the merge alone"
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
    [ "$(calls records 'gh .*--commit')" = 0 ] || fail "records: the merge's run was asked for"

    # --- a review fix: CI and the review and finding it repairs named, not counted, and allowed when the
    # review is due
    fixture fix three
    run fix u task/x --review-fix 9:1
    ends_whole fix 1
    [[ $(log_of fix) == *", CI 321 unfinished (review-fix 9:1, not counted)"* ]] || fail "fix: log line wrong: $(log_of fix)"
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
    run due u task/x
    ends_whole due 1
    [[ ${output##*$'\n'} == "integrate: REVIEW DUE"* ]] || fail "due: its last line does not say the review is due: $output"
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
    refused_early direct "$direct_short: drive: <unit> merged $direct_short, CI none seen; merge 4 of 3" u task/x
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

    : > "$work/done/merges"
}

group_refusals() {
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
    git_in "$work/ahead/repo" commit --quiet --allow-empty -m "later"
    git_in "$work/ahead/repo" push --quiet origin HEAD:refs/heads/main
    git_in "$work/ahead/repo" reset --quiet --hard HEAD~1
    refused_early ahead "origin's main" u task/x
    # github's main too: one that is ahead or apart is left as it is, and nothing goes to either; one that
    # cannot be read holds the merge back.
    fixture github-ahead code
    git_in "$work/github-ahead/repo" push --quiet github "$(git_in "$work/github-ahead/repo" commit-tree -p HEAD -m other 'HEAD^{tree}'):refs/heads/main"
    refused_early github-ahead "github's main" u task/x
    fixture github-gone code
    git -C "$work/github-gone/repo" remote set-url github "$work/github-gone/nowhere.git"
    refused_early github-gone "github cannot be read" u task/x
    # A record could not be added after a last line without its newline: said before anything is pushed.
    fixture newline code
    printf '%s' "$(< "$(state_file newline)")" > "$(state_file newline)"
    git_in "$work/newline/repo" commit --quiet --amend -a -m merge
    refused_early newline "has no newline" u task/x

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
    rm "$work/records-ungated/repo/.git/mork-gate/"*
    run records-ungated u task/x
    ends_whole records-ungated 1

    # --- being on origin is no proof: a squash pushed there by hand is judged like any other
    # by_hand <case>: the merge is on origin, with no record of this command's.
    by_hand() { git_in "$work/$1/repo" push --quiet origin HEAD:refs/heads/main; }
    fixture hand-ungated code
    by_hand hand-ungated
    rm "$work/hand-ungated/repo/.git/mork-gate/"*
    gate_refused hand-ungated "run \`mise run gate\`"
    fixture hand-gated code
    by_hand hand-gated
    tip=$(tip_of hand-gated)
    run hand-gated u task/x
    ends_whole hand-gated 1
    [[ $output == *"gate: $tip passed"* ]] || fail "hand-gated: no gate was judged: $output"
    fixture hand-parent code
    two_parents hand-parent
    by_hand hand-parent
    refused_early hand-parent "has 2 parents" u task/x
    # A code commit that origin has and github lacks, below the merge: it would never get a run of its own.
    fixture github-lacks records
    git_in "$work/github-lacks/repo" reset --quiet --hard HEAD~1
    echo theirs > "$work/github-lacks/repo/p1.txt"
    git_in "$work/github-lacks/repo" commit --quiet -am "a code commit"
    lower=$(head_of github-lacks)
    echo "- 2026-12-16 drive: p merged ${lower:0:8}, CI 9; merge 2 of 3 since the review at $review" >> "$(state_file github-lacks)"
    git_in "$work/github-lacks/repo" commit --quiet -am "its record"
    git_in "$work/github-lacks/repo" merge --squash task/x > /dev/null
    git_in "$work/github-lacks/repo" commit --quiet -m "merge"
    by_hand github-lacks
    refused_early github-lacks "missing from github's main below it" u task/x
    git_in "$work/github-lacks/repo" push --quiet github "$lower:refs/heads/main"
    run github-lacks u task/x
    ends_whole github-lacks 1

    # --- the guard is there, not only asked for: a hook that is missing, or passed over by core.hooksPath,
    # lets a push through, so nothing is pushed, on a run again either
    # guarded <case>: the case's clone with the guard as `mise run hooks` installs it, the real check asked.
    guarded() {
        local repo=$work/$1/repo
        mkdir -p "$repo/.githooks"
        mv "$repo/.git/hooks/pre-push" "$repo/.githooks/pre-push"
        echo '/.githooks/' >> "$repo/.git/info/exclude"
        (cd "$repo" && "$HOOKS" pre-push > /dev/null) || fail "$1: the guard was not installed"
        : > "$work/$1/hooks-real"
    }
    fixture guard code
    guarded guard
    run guard u task/x
    ends_whole guard 1
    [ "$(pushes guard origin)/$(pushes guard github)" = 2/1 ] || fail "guard: the installed guard did not see the pushes"
    fixture guard-missing code
    guarded guard-missing
    rm "$work/guard-missing/repo/.git/hooks/pre-push"
    refused_early guard-missing "not in place" u task/x
    fixture guard-displaced code
    guarded guard-displaced
    git -C "$work/guard-displaced/repo" config core.hooksPath "$work/guard-displaced/no-hooks"
    refused_early guard-displaced "not in place" u task/x
    stopped guard-again code github-fails
    guarded guard-again
    rm "$work/guard-again/repo/.git/hooks/pre-push"
    refused guard-again "not in place" u task/x

    : > "$work/done/refusals"
}

group_recovery() {
    # --- recovery: stopped between the two pushes, the run again gives github the same commit and pushes
    # origin no second time, though the gate's note is gone by then: the push made was gated
    stopped split code github-fails
    merge=$(head_of split)
    [ "$(origin_main split)" = "$merge" ] || fail "split: the first run did not push origin"
    [ "$(github_main split)" != "$merge" ] || fail "split: the first run reached github"
    [ "$(written split)" = 0 ] || fail "split: it logged before both pushes"
    rm -r "$work/split/repo/.git/mork-gate"
    run split u task/x
    ends_whole split 1
    [ "$(pushes split origin)" = 2 ] || fail "split: origin was pushed to $(pushes split origin) times"
    [ "$(pushes split github)" = 2 ] || fail "split: github was not pushed to by each run: $(pushes split github)"
    # Stopped after the log commit, at its push: nothing is pruned or sized yet, and the run again does each.
    stopped unpushed code push-fails
    [ "$(written unpushed)" = 1 ] || fail "unpushed: the record was not committed"
    [ "$(origin_main unpushed)" = "$(head_of unpushed HEAD~1)" ] || fail "unpushed: origin's main is not the merge"
    branch_in unpushed repo || fail "unpushed: it pruned before the record was pushed"
    [ "$(did unpushed)" = 0/0 ] || fail "unpushed: sizes and prunes before the record was pushed: $(did unpushed)"
    run unpushed u task/x
    ends_whole unpushed 1
    ! branch_in unpushed repo || fail "unpushed: the run again kept the branch"
    [ "$(did unpushed)/$(looks unpushed)" = 1/1/1 ] || fail "unpushed: not once each: $(did unpushed), $(looks unpushed) looks"
    # Stopped in the pruning, the record pushed: the run again prunes what is left.
    stopped unpruned code delete-fails
    [ "$(origin_main unpruned)" = "$(head_of unpruned)" ] || fail "unpruned: the record was not pushed before the prune"
    [ "$(written unpruned)" = 1 ] || fail "unpruned: the record is not there"
    git -C "$work/unpruned/origin.git" rev-parse -q --verify refs/heads/task/x > /dev/null || fail "unpruned: the remote branch is gone"
    [ "$(did unpruned)" = 0/0 ] || fail "unpruned: it went on past the stop: $(did unpruned)"
    run unpruned u task/x
    ends_whole unpruned 1
    ! git -C "$work/unpruned/origin.git" rev-parse -q --verify refs/heads/task/x > /dev/null || fail "unpruned: the remote branch is kept"
    [ "$(did unpruned)" = 1/1 ] || fail "unpruned: not once each: $(did unpruned)"
    [ "$(pushes unpruned origin)/$(pushes unpruned github)" = 2/1 ] || fail "unpruned: pushed again"
    # Stopped after the branch's prune, before the size line: the run again records it, once.
    stopped unsized code prune-builds-fails
    ! branch_in unsized repo || fail "unsized: the branch was not pruned before the builds"
    [ "$(did unsized)" = 0/1 ] || fail "unsized: it sized past the stop: $(did unsized)"
    run unsized u task/x
    ends_whole unsized 1
    [ "$(did unsized)" = 1/2 ] || fail "unsized: the size line was not recorded once: $(did unsized)"
    run unsized u task/x
    [ "$status" = 0 ] || fail "unsized again: failed ($status): $output"
    [ "$(did unsized)" = 1/3 ] || fail "unsized again: the size line was recorded again: $(did unsized)"
    # A failed size line: the merge is logged and pushed by then, and the run again records the line alone.
    stopped retry code sizes-fails
    [ "$(origin_main retry)" = "$(head_of retry)" ] || fail "retry: the record was not pushed before sizes"
    [ "$(github_main retry)" = "$(head_of retry HEAD~1)" ] || fail "retry: github was not pushed before sizes"
    [ "$(written retry)" = 1 ] || fail "retry: it sized before it logged"
    : > "$work/retry/sizes-fails"
    run retry u task/x
    [[ $status != 0 && $output == *"its size line is not recorded: run this command again"* ]] \
        || fail "retry: a failed size line does not say what is left ($status): $output"
    rm "$work/retry/sizes-fails"
    run retry u task/x
    ends_whole retry 1
    [ "$(calls retry 'sizes recorded')" = 1 ] || fail "retry: sizes recorded $(calls retry 'sizes recorded') times"
    [ "$(looks retry)" = 1 ] || fail "retry: it looked for the run again"
    [ "$(pushes retry origin)/$(pushes retry github)" = 2/1 ] || fail "retry: pushed again: $(pushes retry origin)/$(pushes retry github)"

    # --- a run that stopped after its push (the record's write was cut) left a code commit on main with no record. The next
    # merge is refused before anything is written, whatever either run's checkpoint says, naming that commit
    # and the record that logs it; once the record is committed below the merge, the merge goes through.
    stopped crashed code write-fails
    crashed=$(head_of crashed)
    crashed_short=${crashed:0:8}
    git_in "$work/crashed/repo" switch --quiet -c task/y
    echo next > "$work/crashed/repo/src.txt"
    git_in "$work/crashed/repo" commit --quiet -am "the next branch"
    note_gate "$work/crashed/repo" HEAD
    git_in "$work/crashed/repo" push --quiet origin task/y
    git_in "$work/crashed/repo" switch --quiet main
    git_in "$work/crashed/repo" merge --squash task/y > /dev/null
    git_in "$work/crashed/repo" commit --quiet -am "merge the next"
    crashed_missing="$crashed_short: drive: <unit> merged $crashed_short, CI none seen; merge 2 of 3 since the review at $review"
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
    [[ $(log_of crashed) == *"drive: u merged $next_short, CI 321 unfinished; merge 3 of 3 since the review at $review"* ]] || fail "crashed: the next merge is not the third: $(log_of crashed)"

    # --- a branch whose tip moves between runs, or during the look for the run on GitHub, is not pruned:
    # between runs nothing is logged; during a run the merge, pushed by then, is logged first
    stopped moved code github-fails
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
    [ "$(written during)" = 1 ] && [ "$(origin_main during)" = "$(head_of during)" ] || fail "during: the record is not on origin"
    [ "$(did during)" = 0/0 ] || fail "during: it went on past the moved tip: $(did during)"
    # Origin's main advancing during the look for the run stops it before it logs or prunes.
    fixture ahead-ci code
    printf '%s\n' '#!/usr/bin/env bash' \
        "git -C $work/ahead-ci/origin.git update-ref refs/heads/main \$(git -C $work/ahead-ci/origin.git commit-tree -p main -m other \$(git -C $work/ahead-ci/origin.git rev-parse main^{tree}))" \
        "rm $work/ahead-ci/gh.hook" > "$work/ahead-ci/gh.hook"
    chmod +x "$work/ahead-ci/gh.hook"
    run ahead-ci u task/x
    [[ $status != 0 && $output == *"origin's main is"* ]] || fail "ahead-ci: it did not stop on origin's moved main: $output"
    branch_in ahead-ci repo || fail "ahead-ci: the local branch was deleted"
    git -C "$work/ahead-ci/origin.git" rev-parse -q --verify refs/heads/task/x > /dev/null || fail "ahead-ci: the remote branch was deleted"
    [ "$(written ahead-ci)" = 0 ] || fail "ahead-ci: it logged"
    [ "$(did ahead-ci)" = 0/0 ] || fail "ahead-ci: it went on: $(did ahead-ci)"

    # --- a failed log commit is finished by the run again, without a second record; so is a failed push
    stopped hook code commit-fails
    [ "$(written hook)" = 1 ] || fail "hook: the log was not written once"
    echo stray > "$work/hook/repo/stray.txt"
    refused hook "not clean" u task/x
    rm -f "$work/hook/repo/stray.txt"
    # The run again commits the record, and then its push is refused: a third run pushes it.
    : > "$work/hook/push-fails"
    run hook u task/x
    [ "$status" != 0 ] || fail "hook: a refused push did not stop it"
    [ "$(did hook)" = 0/0 ] || fail "hook: it went on past the refused push: $(did hook)"
    [ "$(origin_main hook)" != "$(head_of hook)" ] || fail "hook: origin took the log commit"
    rm -f "$work/hook/push-fails"
    run hook u task/x
    ends_whole hook 1

    # --- a write of the record that is cut short leaves the log as it was, and the run again finishes
    stopped torn code write-fails
    git -C "$work/torn/repo" diff --quiet || fail "torn: the cut write changed the log"
    # The record is written with the run the first look saw, whatever is listed by now.
    echo 999 > "$work/torn/gh.run"
    run torn u task/x
    ends_whole torn 1
    [[ $(log_of torn) == *", CI 321 unfinished;"* ]] || fail "torn: the run again changed the record's words: $(log_of torn)"
    [ "$(looks torn)" = 1 ] || fail "torn: it looked for the run again"
    [ "$(git -C "$work/torn/repo" diff --summary HEAD~1)" = "" ] || fail "torn: the written log changed its mode"

    : > "$work/done/recovery"
}

group_prune() {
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

    # a code commit another process makes while the log is written is not pushed with it: the log commit
    # is the gated merge's own child, or nothing more is pushed
    fixture intruder code
    merge=$(head_of intruder)
    printf '%s\n' "#!$BASH" 'echo intruder > intruder.txt' 'git add intruder.txt' 'git commit --quiet -m intruder' > "$work/intruder/written.hook"
    chmod +x "$work/intruder/written.hook"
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
        "git add $state_rel" \
        'git reset -q --soft "$(git commit-tree -p "$head" -p "$side" -m "drive: u merged ${head:0:8}" "$(git write-tree)")"' \
        > "$work/intruder-merge/written.hook"
    chmod +x "$work/intruder-merge/written.hook"
    run intruder-merge u task/x
    [ "$status" != 0 ] || fail "intruder-merge: it did not refuse"
    [[ $output == *"is not the child of ${merge:0:8}"* ]] || fail "intruder-merge: it did not say so: $output"
    [ "$(origin_main intruder-merge)" = "$merge" ] || fail "intruder-merge: origin's main is not the gated merge"
    ! git -C "$work/intruder-merge/origin.git" cat-file -e "$(head_of intruder-merge HEAD^2)^{commit}" 2> /dev/null \
        || fail "intruder-merge: the second parent reached origin"

    : > "$work/done/prune"
}

group_gate() {
    # --- the gate: run in the branch's own worktree, it notes the commit that passed, where the main
    # checkout reads it
    fixture gated code
    rm -r "$work/gated/repo/.git/mork-gate"
    git_in "$work/gated/repo" worktree add --quiet "$work/gated/repo/.claude/worktrees/agent-g" task/x
    tip=$(head_of gated task/x)
    note=$work/gated/repo/.git/mork-gate/$tip
    run_in gated repo/.claude/worktrees/agent-g "$gate"
    [ "$status" = 0 ] || fail "gated: the gate failed ($status): $output"
    [ "$(cat "$note")" = "$tip" ] || fail "gated: no note of $tip"
    [ "$(grep -E '^mise ' "$work/gated/calls")" = $'mise run check\nmise run analysis\nmise run test' ] \
        || fail "gated: not check, analysis and test: $(cat "$work/gated/calls")"
    run gated u task/x
    ends_whole gated 1
    [[ $output == *"gate: $tip passed"* ]] || fail "gated: the merge did not name the commit that passed: $output"
    # Nothing is noted for a tree that is not the commit's, before or after, a HEAD that moved, or a failure.
    # no_note <case> <what the output holds>
    no_note() {
        run_in "$1" repo "$gate"
        [[ $status != 0 && $output == *"$2"* ]] || fail "$1: the gate did not refuse with '$2' ($status): $output"
        [ -z "$(ls "$work/$1/repo/.git/mork-gate")" ] || fail "$1: the gate left a note"
    }
    # during <case> <line>: what happens while the case's gate runs its tests.
    during() {
        printf '%s\n' "#!$BASH" "$2" > "$work/$1/test.hook"
        chmod +x "$work/$1/test.hook"
    }
    for kind in untracked changed made committed failed; do
        fixture "gate-$kind" code
        rm "$work/gate-$kind/repo/.git/mork-gate/"*
    done
    echo stray > "$work/gate-untracked/repo/stray.txt"
    no_note gate-untracked "not clean before the gate"
    [ "$(calls gate-untracked 'mise run')" = 0 ] || fail "gate-untracked: it ran the steps"
    echo more >> "$work/gate-changed/repo/src.txt"
    no_note gate-changed "not clean before the gate"
    during gate-made 'echo stray > stray.txt'
    no_note gate-made "not clean after the gate"
    during gate-committed 'git commit --quiet --allow-empty -m during'
    no_note gate-committed "HEAD moved"
    : > "$work/gate-failed/analysis-fails"
    run_in gate-failed repo "$gate"
    [ "$status" != 0 ] || fail "gate-failed: a failed analysis passed"
    [ -z "$(ls "$work/gate-failed/repo/.git/mork-gate")" ] || fail "gate-failed: the gate left a note"

    # --- a code merge is pushed only when its code passed
    fixture no-note code
    rm "$work/no-note/repo/.git/mork-gate/"*
    gate_refused no-note "run \`mise run gate\`"
    fixture other-note code
    rm "$work/other-note/repo/.git/mork-gate/"*
    note_gate "$work/other-note/repo" HEAD~1
    gate_refused other-note "no commit that passed the gate"
    fixture cut-note code
    cut=$(head_of cut-note task/x)
    printf '%s' "${cut:0:20}" > "$work/cut-note/repo/.git/mork-gate/$cut"
    gate_refused cut-note "no gate has passed"
    refused_early cut-note "usage:" u task/x --local-gate

    # Records that landed between the gate and the merge: merged with no second gate.
    fixture landed-records code
    other_lead landed-records .work/notes.md "a note"
    [ "$(head_of landed-records 'HEAD^{tree}')" != "$(head_of landed-records 'task/x^{tree}')" ] \
        || fail "landed-records: the fixture's records did not land"
    run landed-records u task/x
    ends_whole landed-records 1
    # Code that landed: the gate is stale, and main, origin and github stay as they were.
    fixture landed-code code
    other_lead landed-code other.txt "their code"
    echo "- 2026-12-16 drive: q merged $(head_of landed-code HEAD~1 | cut -c1-8), CI 9 unfinished; merge 2 of 3 since the review at $review" >> "$(state_file landed-code)"
    git_in "$work/landed-code/repo" reset --quiet --soft HEAD~1
    git_in "$work/landed-code/repo" commit --quiet -m "their record" -- "$(state_file landed-code)"
    git_in "$work/landed-code/repo" push --quiet origin main
    git_in "$work/landed-code/repo" commit --quiet -m "merge"
    gate_refused landed-code "take main into the branch"

    # --- --check says the same of what is staged, before there is a commit to undo, and writes nothing
    # checked <case> <what the output holds> <status wanted: 0 or 1>
    checked() {
        local head
        head=$(head_of "$1")
        run_in "$1" repo "$integrate" --check task/x
        [[ $status == "$3" && $output == *"$2"* ]] || fail "$1: --check ($status) did not say '$2': $output"
        [ "$(head_of "$1")" = "$head" ] || fail "$1: --check moved main"
        [ ! -e "$work/$1/out/integrate" ] || fail "$1: --check left a checkpoint"
        [ "$(pushes "$1" origin)" = 0 ] || fail "$1: --check pushed"
    }
    fixture check code
    checked check "nothing is staged" 1
    git_in "$work/check/repo" reset --quiet --soft HEAD~1
    checked check "has this merge's code" 0
    rm "$work/check/repo/.git/mork-gate/"*
    checked check "git reset --merge" 1
    fixture check-records records
    git_in "$work/check-records/repo" reset --quiet --soft HEAD~1
    rm "$work/check-records/repo/.git/mork-gate/"*
    checked check-records "owes no gate" 0

    # --- two sessions under the lock on main: the second waits, and is refused since the first one's code
    # made its gate stale. The first is held at its sizes until the second has found the lock taken.
    fixture pair code
    repo=$work/pair/repo
    git_in "$repo" reset --quiet --hard HEAD~1
    git_in "$repo" switch --quiet -c task/y
    echo theirs > "$repo/theirs.txt"
    git_in "$repo" add --all
    git_in "$repo" commit --quiet -m "the other branch"
    note_gate "$repo" HEAD
    git_in "$repo" push --quiet origin task/y
    git_in "$repo" switch --quiet main
    mkfifo "$work/pair/held" "$work/pair/release" "$work/pair/waiting"
    : > "$work/pair/sizes-holds"
    # session <unit> <branch>: what a lead runs under the lock: squash, ask, commit, integrate.
    printf '%s\n' "#!$BASH" 'set -eu' \
        'git merge --squash "$2" > /dev/null' \
        "\"$integrate\" --check \"\$2\" || { git reset --quiet --merge; exit 3; }" \
        'git commit --quiet -m merge' \
        "\"$integrate\" \"\$1\" \"\$2\"" > "$work/bin/session"
    chmod +x "$work/bin/session"
    (run_in pair repo flock "$work/pair/lock" session u task/x; printf '%s\n%s' "$status" "$output" > "$work/pair/first") &
    if timeout 60 "$BASH" -c 'read -r _ < "$1"' - "$work/pair/held"; then
        rm "$work/pair/sizes-holds"
        (run_in pair repo "$BASH" -c 'flock -n "$1" true && exit 4; echo > "$2"; flock "$1" session v task/y' - "$work/pair/lock" "$work/pair/waiting"
         printf '%s\n%s' "$status" "$output" > "$work/pair/second") &
        timeout 60 "$BASH" -c 'read -r _ < "$1"' - "$work/pair/waiting" || fail "pair: the second session found the lock free"
        timeout 60 "$BASH" -c 'echo > "$1"' - "$work/pair/release" || fail "pair: the first session was not held"
    else
        fail "pair: the first session never reached its sizes"
    fi
    wait
    [ "$(head -n1 "$work/pair/first")" = 0 ] || fail "pair: the first failed: $(cat "$work/pair/first")"
    [[ $(head -n1 "$work/pair/second") == 3 && $(cat "$work/pair/second") == *"take main into the branch"* ]] \
        || fail "pair: the second was not refused for its stale gate: $(cat "$work/pair/second")"
    [ "$(written pair)" = 1 ] || fail "pair: the first was not logged once"
    [ "$(origin_main pair)" = "$(head_of pair)" ] || fail "pair: origin moved past the first merge's log"

    : > "$work/done/gate"
}

group_ci() {
    # --- a second merge while the first one's run still runs: pushed, logged and counted, each with its run
    fixture second code
    run second u task/x
    ends_whole second 1
    first=$(head_of second HEAD~1)
    git_in "$work/second/repo" switch --quiet -c task/y
    echo next > "$work/second/repo/src.txt"
    git_in "$work/second/repo" commit --quiet -am "the next branch"
    note_gate "$work/second/repo" HEAD
    git_in "$work/second/repo" push --quiet origin task/y
    git_in "$work/second/repo" switch --quiet main
    git_in "$work/second/repo" merge --squash task/y > /dev/null
    git_in "$work/second/repo" commit --quiet -am "merge the next"
    next=$(head_of second)
    echo "321 $first in_progress " > "$work/second/gh.main"
    echo 322 > "$work/second/gh.run"
    run second u task/y
    ends_whole second 2
    [[ $output == *"main-runs: run 321 of ${first:0:8}: unfinished"* ]] || fail "second: the running run is not told: $output"
    [[ $(log_of second) == *"drive: u merged ${next:0:8}, CI 322 unfinished; merge 3 of 3 since the review at $review"* ]] \
        || fail "second: the second merge's record is wrong: $(log_of second)"
    [[ $output == *"REVIEW DUE"* ]] || fail "second: the third counted merge did not say the review is due: $output"

    # --- main-runs: after the third counted merge, before the review is logged
    # The code commits since the review are the two logged ones and the second merge; the commit under the
    # first merge changes records alone.
    earlier=$(head_of second "$first~2")
    records_only=$(head_of second "$first~1")
    # runs <line>...: main's runs as gh lists them, then main-runs's status and output.
    runs() {
        printf '%s\n' "$@" > "$work/second/gh.main"
        run_in second repo "$main_runs"
    }
    # told <what> <status wanted> <what the output holds>
    told() { [[ $status == "$2" && $output == *"$3"* ]] || fail "main-runs $1: status $status, wanted $2 and '$3': $output"; }
    runs "322 $next completed success" "321 $first completed success" "300 $earlier completed success"
    told "all green" 0 "is green, and every code commit has one"
    runs "322 $next completed success" "321 $first completed failure" "300 $earlier completed success"
    told "an older run red after a newer one ended green" 0 "run 321 of ${first:0:8}: failure"
    runs "322 $next completed success" "321 $first completed success" "310 $records_only completed cancelled" \
        "300 $earlier completed success"
    told "a records commit's" 0 "run 310 of ${records_only:0:8}: cancelled"
    runs "322 $next completed failure" "321 $first completed success" "300 $earlier completed success"
    told "the third's ended red just before the review is logged" 0 "run 322 of ${next:0:8}: failure"
    runs "322 $next in_progress " "321 $first completed success" "300 $earlier completed success"
    told "the third's still running" 3 "run 322 of ${next:0:8}: unfinished"
    runs "321 $first completed success" "300 $earlier completed success"
    told "the third's not listed yet" 3 "code commit ${next:0:8} has no run"
    # A run dispatched at that very commit, on whatever branch, stands for the one main lacks.
    # made_up <line>: the same runs of main, and this dispatched one.
    made_up() {
        echo "$1" > "$work/second/gh.dispatched"
        runs "321 $first completed success" "300 $earlier completed success"
    }
    made_up "400 $next completed success"
    told "a green recovery run" 0 "is green, and every code commit has one"
    made_up "400 $next completed failure"
    told "a red recovery run" 0 "run 400 of ${next:0:8}: failure"
    made_up "400 $next in_progress "
    told "an unfinished recovery run" 3 "run 400 of ${next:0:8}: unfinished"
    echo "400 $next completed success" > "$work/second/gh.dispatched"
    runs "322 $next completed failure" "321 $first completed success" "300 $earlier completed success"
    told "a recovery run next to main's red one" 0 "run 322 of ${next:0:8}: failure"
    grep -q -- "--workflow ci.yml --event workflow_dispatch --created >=2026-11-30 " "$work/second/calls" \
        || fail "main-runs: it did not ask for the dispatched runs: $(grep created "$work/second/calls")"
    rm "$work/second/gh.dispatched"
    : > "$work/second/gh.fails"
    runs "322 $next completed success"
    told "GitHub out of reach" 1 "GitHub cannot be reached"
    grep -q -- "run list -R bvbahr/mork --workflow ci.yml --branch main --created >=2026-11-30 " "$work/second/calls" \
        || fail "main-runs: it did not ask for main's runs since the review: $(grep created "$work/second/calls")"
    rm "$work/second/gh.fails"
    # A review's line that is written and not committed, staged or not, does not hide the runs it answers for.
    for written_as in unstaged staged; do
        echo "- 2026-12-16 review 10: 0 must, 0 should; the count restarts here, merge 0 of 3 since the review at ${next:0:8}" \
            >> "$(state_file second)"
        [ "$written_as" = unstaged ] || git_in "$work/second/repo" add --all
        runs "322 $next completed failure" "321 $first completed success" "300 $earlier completed success"
        told "a red run under a review line $written_as" 0 "run 322 of ${next:0:8}: failure"
        runs "322 $next in_progress " "321 $first completed success" "300 $earlier completed success"
        told "an unfinished run under a review line $written_as" 3 "run 322 of ${next:0:8}: unfinished"
        git_in "$work/second/repo" reset --quiet --hard
    done
    # integrate tells the same at its start, and goes on: with a red run, and with no answer at all; the run
    # of the merge that is not listed yet is none.
    fixture red code
    merge=$(head_of red)
    prior=$(head_of red HEAD~2)
    echo "99 $prior completed failure" > "$work/red/gh.main"
    : > "$work/red/gh.run"
    run red u task/x
    ends_whole red 1
    [[ $output == *"main-runs: run 99 of ${prior:0:8}: failure"* ]] || fail "red: the red run is not told: $output"
    [[ $output != *"${merge:0:8} has no run"* ]] || fail "red: a commit not pushed yet is told as without a run: $output"
    [[ $(log_of red) == *"drive: u merged ${merge:0:8}, CI none seen; merge 2 of 3"* ]] || fail "red: an unlisted run is not logged as none seen: $(log_of red)"
    ! branch_in red repo || fail "red: a run not seen kept the branch"
    # A run not listed is looked for a few times, a few seconds apart, and then told as none seen.
    [ "$(looks red)/$(calls red '^sleep 4$')" = 5/4 ] || fail "red: $(looks red) looks, $(calls red '^sleep 4$') pauses"
    # A run GitHub lists only at the third look is the one logged, with no look after it.
    fixture late code
    : > "$work/late/gh.run"
    printf '%s\n' "#!$BASH" '[ "$(grep -c -- --commit "$STUB_DIR/calls")" -lt 3 ] || echo 321 > "$STUB_DIR/gh.run"' > "$work/late/gh.hook"
    chmod +x "$work/late/gh.hook"
    run late u task/x
    ends_whole late 1
    [[ $(log_of late) == *", CI 321 unfinished;"* ]] || fail "late: a run listed late is not logged: $(log_of late)"
    [ "$(looks late)" = 3 ] || fail "late: $(looks late) looks"
    fixture deaf code
    : > "$work/deaf/gh.fails"
    run deaf u task/x
    ends_whole deaf 1
    [[ $output == *"GitHub cannot be reached"* ]] || fail "deaf: it did not say GitHub is out of reach: $output"
    [[ $(log_of deaf) == *", CI none seen;"* && $(looks deaf) = 5 ]] || fail "deaf: not logged as none seen after its looks: $(log_of deaf)"

    # --- a reused run: a green run of the branch tested the merge's code; a run of other code, a red or
    # unfinished one, or none is refused before anything is written
    fixture reuse code
    rm "$work/reuse/repo/.git/mork-gate/"*
    merge=$(head_of reuse)
    short=${merge:0:8}
    [ "$(head_of reuse "$merge^{tree}")" = "$(head_of reuse "$(tip_of reuse)^{tree}")" ] || fail "reuse: the fixture's trees differ"
    printf '%s\n' "700 $(head_of reuse HEAD~1) completed success" "600 $(tip_of reuse) completed failure" \
        "500 $(tip_of reuse) completed success" "400 $(tip_of reuse) completed success" > "$work/reuse/gh.branch"
    gate_args=(--reuse-ci)
    run reuse u task/x
    ends_whole reuse 1
    [[ $output == *"gate: CI run 500 of task/x tested this merge's code "* ]] || fail "reuse: the output does not name the run and tree: $output"
    [[ $(log_of reuse) == *"drive: u merged $short, CI 321 unfinished, gate: run 500 of the branch, tree "* ]] || fail "reuse: the log line does not name the run: $(log_of reuse)"
    [[ $(log_of reuse) == *"; merge 2 of 3 since the review at $review"* ]] || fail "reuse: the merge is not counted: $(log_of reuse)"
    grep -q -- "--branch task/x --event workflow_dispatch" "$work/reuse/calls" || fail "reuse: gh was not asked for the branch's dispatched runs"
    tree=$(git -C "$work/reuse/repo" rev-parse "$merge^{tree}")
    [[ $(log_of reuse) == *"tree ${tree:0:12}"* ]] || fail "reuse: the log line does not name the tree"
    # records that landed since the run do not make it another code
    fixture reuse-records code
    other_lead reuse-records .work/notes.md "a note"
    cp "$work/reuse/gh.branch" "$work/reuse-records/gh.branch"
    run reuse-records u task/x
    ends_whole reuse-records 1

    # the stated gate holds through a run again: the log of the second run still says the reuse
    fixture reuse-again code
    cp "$work/reuse/gh.branch" "$work/reuse-again/gh.branch"
    : > "$work/reuse-again/github-fails"
    run reuse-again u task/x
    [ "$status" != 0 ] || fail "reuse-again: the run was not stopped"
    rm -f "$work/reuse-again/github-fails"
    gate_args=()
    run reuse-again u task/x
    ends_whole reuse-again 1
    [[ $(log_of reuse-again) == *", gate: run 500 of the branch, tree "* ]] || fail "reuse-again: the second run lost the reuse: $(log_of reuse-again)"

    # another tree: the squash holds a change the branch's tested tree lacks
    fixture other-tree squash-extra
    printf '%s\n' "500 $(tip_of other-tree) completed success" > "$work/other-tree/gh.branch"
    gate_args=(--reuse-ci)
    gate_refused other-tree "integrate without --reuse-ci"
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
        gate_refused "reuse-$kind" "integrate without --reuse-ci"
        [[ $output != *"within the newest"* ]] || fail "reuse-$kind: it blamed the search bound for a short list: $output"
    done
    # a full list of runs, none eligible, says the search was bounded
    fixture reuse-full code
    for i in $(seq 1 100); do echo "$((1000 + i)) $(tip_of reuse-full) completed failure"; done > "$work/reuse-full/gh.branch"
    gate_refused reuse-full "within the newest 100"
    gate_args=()

    : > "$work/done/ci"
}

# template <kind>: the kind's clone, which the cases copy.
template() {
    build_fixture "$1" "$work/templates/$1"
    : > "$work/done/$1"
    [ "$failed" = 0 ]
}
# group <name>: the group's cases, failing when one of them did.
group() {
    group=$1
    mkdir -p "$work/templates/$group"
    "group_$group"
    [ "$failed" = 0 ]
}
# at_once <function> <name>...: the function on each name, all at once, each in a shell of its own with
# its output kept, and printed whole when it fails. One that died, or that did not get to the end of
# what it had to do (which leaves no $work/done/<name>), is a failure.
at_once() {
    local function=$1 name status
    local -A started=()
    shift
    for name in "$@"; do
        ("$function" "$name") > "$work/log/$name" 2>&1 &
        started[$name]=$!
    done
    for name in "$@"; do
        status=0
        wait "${started[$name]}" || status=$?
        if [ "$status" != 0 ] || [ ! -e "$work/done/$name" ]; then
            cat "$work/log/$name" >&2
            [ -e "$work/done/$name" ] || fail "$name ended early (status $status)"
            fail "$name failed"
        fi
    done
}

mkdir -p "$work/done" "$work/log"
at_once template code records rename squash-extra squash-whitespace
at_once template empty dirty two three
[ "$failed" = 0 ] || exit 1
# The review's commit, the same one in every fixture, is the history's first.
review=$(git -C "$work/templates/code/repo" rev-list --max-parents=0 HEAD)
review=${review:0:8}
at_once group merges refusals recovery prune gate ci

# Every push of main a run made, of any case, required the guard (the branch's deletion does not). Looked
# at here, in the script's own shell: a `fail` in a command substitution or another shell of the script's
# would be lost.
unguarded='^pre-push [a-z]* refs/heads/main required=unset'
while IFS= read -r file; do
    case_name=${file#"$work/"}
    fail "${case_name%/calls}: a push did not require the guard: $(grep -m1 -- "$unguarded" "$file")"
done < <(grep -l -- "$unguarded" "$work"/*/calls)

ran=$(grep -c . "$work/ran")
if [ "$failed" != 0 ]; then
    echo "integrate-test: failed, $ran cases ran" >&2
    exit 1
fi
echo "integrate-test: ok, $ran cases"
