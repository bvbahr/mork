#!/usr/bin/env bash
# Proves the push guard (.githooks/pre-push) refuses what names the private content, and mise-tasks/hooks installs it,
# on isolated scratch file:// repositories.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$here/scripts/asserts.sh"

# Never consult host-local private configuration during tests, nor how strict the caller wants the
# push guard: an installed one has to ask for that itself.
unset MORK_PRIVATE_CONTENT_URL MORK_PRIVATE_CONTENT_DIR MORK_PRIVATE_CONTENT_PIN MORK_PRE_PUSH_REQUIRED

mkdir -p "$run_dir"
work=$(mktemp -d "$run_dir/pre-push-test.XXXXXX")
remove_on_exit "$work"
trap 'exit 130' INT
trap 'exit 143' TERM

failed=0
test_build=$work/build
mkdir -p "$test_build"

# ================================================================================================
# Pre-push leak guard (.githooks/pre-push)
# ================================================================================================
# Allow fault-injection verification to substitute a mutated hook path without editing the script.
guard_hook=${MORK_TEST_PRE_PUSH_HOOK:-$here/.githooks/pre-push}
guard_dir=$work/guard
fake_home=$guard_dir/home
guard_hooks=$guard_dir/hooks
mkdir -p "$guard_dir" "$fake_home/.config" "$guard_hooks"
cp "$guard_hook" "$guard_hooks/pre-push"
chmod +x "$guard_hooks/pre-push"

# Private deny source for guard tests (distinct repo name 'privvault', multi-word term 'Shadow Realm').
guard_priv=$guard_dir/priv-clone
mkdir -p "$guard_priv"
cat > "$guard_priv/.mork-deny" <<'EOF'
# comment mentioning commentword

  # indented comment mentioning indentedword
alpha
Shadow Realm
Zorblax
EOF
guard_priv_url="ssh://git@gitea.invalid:2222/someorg/privvault.git"

# The guard reads .mork-deny from the cache the task fetches where no clone is set (10c), so the task fills one here.
cache_repo=$guard_dir/cache-remote.git
cache_seed=$guard_dir/cache-seed
git init -q --bare -b main "$cache_repo"
git init -q -b main "$cache_seed"
git -C "$cache_seed" config user.name test-author
git -C "$cache_seed" config user.email test-author@localhost
git -C "$cache_seed" config commit.gpgsign false
printf '%s\n' 'alpha' 'beta' > "$cache_seed/.mork-deny"
git -C "$cache_seed" add -A
git -C "$cache_seed" commit -q -m "private content"
git -C "$cache_seed" push -q "file://$cache_repo" main
cached_sha=$(git -C "$cache_seed" rev-parse HEAD)
printf '%s\n' "$cached_sha" > "$guard_dir/cached.pin"
env -u MORK_PRIVATE_CONTENT_DIR MORK_BUILD="$test_build" MORK_OUT="$work/out" CARGO_TARGET_DIR="$cargo_dir" \
    MORK_RUN_DIR="$work/run" MORK_PRIVATE_CONTENT_PIN="$guard_dir/cached.pin" \
    MORK_PRIVATE_CONTENT_URL="file://$cache_repo" "$here/mise-tasks/private-content" fetch > /dev/null

# run_guard_push <repo> [ENV=VAL...] -- <git push args...>
# Runs git push with isolated HOME/XDG/mise env so host mise config is never consulted.
run_guard_push() {
    local repo=$1
    shift
    local env_args=()
    while [ "$#" -gt 0 ] && [ "$1" != "--" ]; do
        env_args+=("$1")
        shift
    done
    [ "${1:-}" = "--" ] && shift
    status=0
    env -u MORK_PRIVATE_CONTENT_URL -u MORK_PRIVATE_CONTENT_DIR -u MORK_PRIVATE_CONTENT_PIN \
        HOME="$fake_home" XDG_CONFIG_HOME="$fake_home/.config" \
        MISE_GLOBAL_CONFIG_FILE=/dev/null MISE_CONFIG_DIR="$fake_home/.config/mise" \
        MORK_PRE_PUSH_IN_MISE=1 MORK_BUILD="$test_build" \
        "${env_args[@]}" \
        git -C "$repo" push "$@" > "$work/stdout" 2> "$work/stderr" || status=$?
}

# run_guard_direct <repo> <stdin-file> [ENV=VAL...] -- <remote-name> <remote-url>
run_guard_direct() {
    local repo=$1 stdin_file=$2
    shift 2
    local env_args=()
    while [ "$#" -gt 0 ] && [ "$1" != "--" ]; do
        env_args+=("$1")
        shift
    done
    [ "${1:-}" = "--" ] && shift
    status=0
    (
        cd "$repo"
        env -u MORK_PRIVATE_CONTENT_URL -u MORK_PRIVATE_CONTENT_DIR -u MORK_PRIVATE_CONTENT_PIN \
            HOME="$fake_home" XDG_CONFIG_HOME="$fake_home/.config" \
            MISE_GLOBAL_CONFIG_FILE=/dev/null MISE_CONFIG_DIR="$fake_home/.config/mise" \
            MORK_PRE_PUSH_IN_MISE=1 MORK_BUILD="$test_build" \
            "${env_args[@]}" \
            "$guard_hooks/pre-push" "$@" < "$stdin_file"
    ) > "$work/stdout" 2> "$work/stderr" || status=$?
}

# run_guard_mise <scratch-home> [ENV=VAL...] -- <command...>
# Runs a command through mise with an isolated scratch HOME/XDG/mise env and MISE_CEILING_PATHS
# at $guard_dir so mise never walks above the guard scratch folder into host mise config.
run_guard_mise() {
    local scratch_home=$1
    shift
    local env_args=()
    while [ "$#" -gt 0 ] && [ "$1" != "--" ]; do
        env_args+=("$1")
        shift
    done
    [ "${1:-}" = "--" ] && shift
    status=0
    env -u MORK_PRIVATE_CONTENT_URL -u MORK_PRIVATE_CONTENT_DIR -u MORK_PRIVATE_CONTENT_PIN \
        -u MORK_PRE_PUSH_IN_MISE -u MISE_TRUSTED_CONFIG_PATHS \
        HOME="$scratch_home" XDG_CONFIG_HOME="$scratch_home/.config" \
        XDG_DATA_HOME="$scratch_home/.local/share" XDG_CACHE_HOME="$scratch_home/.cache" \
        XDG_STATE_HOME="$scratch_home/.local/state" \
        MISE_GLOBAL_CONFIG_FILE="$scratch_home/.config/mise/config.toml" \
        MISE_CONFIG_DIR="$scratch_home/.config/mise" \
        MISE_CEILING_PATHS="$guard_dir" \
        "${env_args[@]}" \
        "$@" > "$work/stdout" 2> "$work/stderr" || status=$?
}

init_pub_repo() {
    local name=$1
    local bare=$guard_dir/$name-remote.git
    local local_repo=$guard_dir/$name-local
    git init -q --bare -b main "$bare"
    git init -q -b main "$local_repo"
    git -C "$local_repo" config user.name "Clean Author"
    git -C "$local_repo" config user.email "clean@localhost"
    git -C "$local_repo" config commit.gpgsign false
    git -C "$local_repo" config core.hooksPath "$guard_hooks"
    git -C "$local_repo" remote add origin "file://$bare"
    echo "initial clean line" > "$local_repo/readme.txt"
    git -C "$local_repo" add readme.txt
    git -C "$local_repo" commit -q -m "initial clean commit"
    # Seed the bare remote as an unconfigured push.
    run_guard_push "$local_repo" -- -u origin main
    assert_status 0 "seed $name remote"
}

assert_guard_refused() {
    local label=$1 expect_subj=$2 expect_cat=$3
    shift 3
    if [ "$status" -eq 0 ]; then
        fail "$label: push unexpectedly succeeded (stderr: $(cat "$work/stderr"))"
        return 0
    fi
    assert_stderr_has "pre-push: refused: $expect_subj: $expect_cat" "$label category"
    local forbidden
    for forbidden in "$@"; do
        assert_stderr_lacks "$forbidden" "$label zero-leak"
    done
}

# 10a. Unconfigured host exits 0 even with forbidden terms.
init_pub_repo uncfg
echo "alpha shadow realm privvault" > "$guard_dir/uncfg-local/note.txt"
git -C "$guard_dir/uncfg-local" add note.txt
git -C "$guard_dir/uncfg-local" commit -q -m "mention alpha"
run_guard_push "$guard_dir/uncfg-local" -- origin main
assert_status 0 "unconfigured host allows push"

# 10b. mise x re-exec loads host mise config when MORK_PRE_PUSH_IN_MISE is unset.
init_pub_repo miseexec
mise_home=$guard_dir/mise-home
mkdir -p "$mise_home/.config/mise" "$mise_home/.local/share/mise" "$mise_home/.cache/mise" "$mise_home/.local/state/mise"
cat > "$mise_home/.config/mise/config.toml" <<EOF
[env]
MORK_PRIVATE_CONTENT_URL = "$guard_priv_url"
MORK_PRIVATE_CONTENT_DIR = "$guard_priv"
EOF
echo "alpha leak via mise" > "$guard_dir/miseexec-local/leak.txt"
git -C "$guard_dir/miseexec-local" add leak.txt
git -C "$guard_dir/miseexec-local" commit -q -m "clean msg"
mise_leak_sha=$(git -C "$guard_dir/miseexec-local" rev-parse --short HEAD)
run_guard_mise "$mise_home" \
    "MISE_TRUSTED_CONFIG_PATHS=$mise_home:$guard_dir/miseexec-local" \
    -- git -C "$guard_dir/miseexec-local" push origin main
assert_guard_refused "mise x re-exec catches leak" "$mise_leak_sha" "added line" "alpha" "privvault" "leak.txt"
git -C "$guard_dir/miseexec-local" reset -q --hard origin/main
echo "clean via mise" > "$guard_dir/miseexec-local/clean.txt"
git -C "$guard_dir/miseexec-local" add clean.txt
git -C "$guard_dir/miseexec-local" commit -q -m "clean mise push"
run_guard_mise "$mise_home" \
    "MISE_TRUSTED_CONFIG_PATHS=$mise_home:$guard_dir/miseexec-local" \
    -- git -C "$guard_dir/miseexec-local" push origin main
assert_status 0 "mise x re-exec allows clean push"

# 10c. Fail-closed error modes: no clone/cache, unreadable .mork-deny, git error.
init_pub_repo failclosed
echo "clean change" > "$guard_dir/failclosed-local/ok.txt"
git -C "$guard_dir/failclosed-local" add ok.txt
git -C "$guard_dir/failclosed-local" commit -q -m "clean commit"

# Missing private.pin with URL set (no clone).
run_guard_push "$guard_dir/failclosed-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_PIN=$work/no-pin.pin" -- origin main
assert_status 1 "fail closed: missing pin and no clone"
assert_stderr_has "no private clone or cache" "missing pin reason"
assert_stderr_lacks "privvault" "missing pin redacts URL"

# Valid pin but cache absent (no clone).
uncached_pin=$guard_dir/uncached.pin
printf '%s\n' "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa" > "$uncached_pin"
run_guard_push "$guard_dir/failclosed-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_PIN=$uncached_pin" -- origin main
assert_status 1 "fail closed: missing cache and no clone"
assert_stderr_has "no private clone or cache" "missing cache reason"

# Non-existent MORK_PRIVATE_CONTENT_DIR (must not echo its path!).
run_guard_push "$guard_dir/failclosed-local" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_dir/missing-privvault-clone" -- origin main
assert_status 1 "fail closed: missing clone dir"
assert_stderr_has "no private clone or cache" "missing clone reason"
assert_stderr_lacks "missing-privvault-clone" "missing clone redacts dir path"

# Missing .mork-deny in clone.
empty_priv=$guard_dir/empty-priv
mkdir -p "$empty_priv"
run_guard_push "$guard_dir/failclosed-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$empty_priv" -- origin main
assert_status 1 "fail closed: missing .mork-deny"
assert_stderr_has "unreadable .mork-deny" "missing deny reason"

# Unreadable .mork-deny (chmod 000).
unreadable_priv=$guard_dir/unreadable-priv
mkdir -p "$unreadable_priv"
printf '%s\n' "alpha" > "$unreadable_priv/.mork-deny"
chmod 000 "$unreadable_priv/.mork-deny"
run_guard_push "$guard_dir/failclosed-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$unreadable_priv" -- origin main
chmod 644 "$unreadable_priv/.mork-deny"
assert_status 1 "fail closed: chmod 000 .mork-deny"
assert_stderr_has "unreadable .mork-deny" "unreadable deny reason"

# Empty or comment-only .mork-deny must refuse even when MORK_PRIVATE_CONTENT_URL adds URL terms.
comment_only_priv=$guard_dir/comment-only-priv
mkdir -p "$comment_only_priv"
printf '# only comments\n\n  # indented comment\n' > "$comment_only_priv/.mork-deny"
run_guard_push "$guard_dir/failclosed-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$comment_only_priv" -- origin HEAD:refs/heads/comment-only-test
assert_status 1 "fail closed: comment-only .mork-deny with URL set"
assert_stderr_has "unreadable .mork-deny" "comment-only deny reason"
assert_stderr_lacks "privvault" "comment-only deny redacts URL"

zero_byte_priv=$guard_dir/zero-byte-priv
mkdir -p "$zero_byte_priv"
: > "$zero_byte_priv/.mork-deny"
run_guard_push "$guard_dir/failclosed-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$zero_byte_priv" -- origin HEAD:refs/heads/zero-byte-test
assert_status 1 "fail closed: empty .mork-deny with URL set"
assert_stderr_has "unreadable .mork-deny" "empty deny reason"
assert_stderr_lacks "privvault" "empty deny redacts URL"

# Awk scanner must not mask a BEGIN read failure with END's exit 0.
extracted_awk=$guard_dir/extracted.awk
awk '/^cat > "\$awk_prog" <<'\''AWK'\''$/ { p = 1; next } /^AWK$/ { p = 0 } p' "$guard_hook" > "$extracted_awk"
awk_rc=0
LC_ALL=C awk -v sep=__S__ -v patfile="$guard_dir/no-such-patfile" -f "$extracted_awk" < /dev/null >/dev/null 2>&1 || awk_rc=$?
[ "$awk_rc" -eq 2 ] || fail "awk scanner BEGIN failure exited $awk_rc, want 2"

# Git error (non-existent local OID fed to pre-push).
printf 'refs/heads/main %s refs/heads/main %s\n' \
    "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb" \
    "0000000000000000000000000000000000000000" > "$guard_dir/bad-oid.in"
run_guard_direct "$guard_dir/failclosed-local" "$guard_dir/bad-oid.in" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin "file://$guard_dir/failclosed-remote.git"
assert_status 1 "fail closed: git error on missing OID"
assert_stderr_has "git error" "missing OID git error reason"

# Cache-based lookup (MORK_PRIVATE_CONTENT_DIR unset, the cache filled above).
run_guard_push "$guard_dir/failclosed-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_PIN=$guard_dir/cached.pin" -- origin main
assert_status 0 "guard reads cached .mork-deny when clone unset (clean push)"

echo "alpha via cache" > "$guard_dir/failclosed-local/cache-leak.txt"
git -C "$guard_dir/failclosed-local" add cache-leak.txt
git -C "$guard_dir/failclosed-local" commit -q -m "clean"
cache_leak_sha=$(git -C "$guard_dir/failclosed-local" rev-parse --short HEAD)
run_guard_push "$guard_dir/failclosed-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_PIN=$guard_dir/cached.pin" -- origin main
assert_guard_refused "guard reads cached .mork-deny (dirty push)" "$cache_leak_sha" "added line" "alpha" "cache-leak.txt"

# 10d. .mork-deny comments/empty lines, case-insensitive whole-word matching (single & multi-word),
# and repo name anywhere in an address or path.
init_pub_repo matching
cat > "$guard_dir/matching-local/clean.txt" <<'EOF'
# comment mentioning commentword
  # indented comment mentioning indentedword
alphabet prealpha alpha2 are longer words so allowed
overshadow realm and shadow realms are not whole-word matches
gitea.invalid and someorg and myprivvaultx are allowed
EOF
git -C "$guard_dir/matching-local" add clean.txt
git -C "$guard_dir/matching-local" commit -q -m "clean words only"
run_guard_push "$guard_dir/matching-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
assert_status 0 "matching allows comments, substrings, and non-matching words"

for case_spec in \
    "upper-single:ALPHA is uppercase" \
    "ident-boundary:use alpha_helper here" \
    "multi-word:entering the Shadow  Realm now" \
    "repo-https:see https://other.host/otherorg/privvault" \
    "repo-scp:clone git@other.host:other/privvault.git" \
    "repo-path:file at /home/dev/devel/privvault/notes.md" \
    "repo-snake:backup in privvault_backup dir"; do
    label=${case_spec%%:*}
    line=${case_spec#*:}
    git -C "$guard_dir/matching-local" reset -q --hard origin/main
    printf '%s\n' "$line" > "$guard_dir/matching-local/case.txt"
    git -C "$guard_dir/matching-local" add case.txt
    git -C "$guard_dir/matching-local" commit -q -m "test $label"
    csha=$(git -C "$guard_dir/matching-local" rev-parse --short HEAD)
    run_guard_push "$guard_dir/matching-local" \
        "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
        "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
    assert_guard_refused "matching ($label)" "$csha" "added line" \
        "alpha" "ALPHA" "Shadow" "Realm" "privvault" "case.txt" "other.host"
done

# 10e. Every scan category + intermediate commits + committed-then-deleted + evil merge + annotated tag + zero-leak.
init_pub_repo categories

# Ref name (pushed on already-pushed clean commit).
run_guard_push "$guard_dir/categories-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin HEAD:refs/heads/alpha-feature
assert_guard_refused "category: ref name" "ref" "ref name" "alpha-feature" "alpha"

# Author name.
git -C "$guard_dir/categories-local" reset -q --hard origin/main
echo "clean 1" > "$guard_dir/categories-local/a.txt"
git -C "$guard_dir/categories-local" add a.txt
GIT_AUTHOR_NAME="Alpha Dev" git -C "$guard_dir/categories-local" commit -q -m "clean msg"
asha=$(git -C "$guard_dir/categories-local" rev-parse --short HEAD)
run_guard_push "$guard_dir/categories-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
assert_guard_refused "category: author" "$asha" "author" "Alpha" "Dev"

# Committer name.
git -C "$guard_dir/categories-local" reset -q --hard origin/main
echo "clean 2" > "$guard_dir/categories-local/c.txt"
git -C "$guard_dir/categories-local" add c.txt
GIT_COMMITTER_NAME="Alpha Bot" git -C "$guard_dir/categories-local" commit -q -m "clean msg"
csha=$(git -C "$guard_dir/categories-local" rev-parse --short HEAD)
run_guard_push "$guard_dir/categories-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
assert_guard_refused "category: committer" "$csha" "committer" "Alpha" "Bot"

# Intermediate commit message (dirty commit in middle, clean commit at tip).
git -C "$guard_dir/categories-local" reset -q --hard origin/main
echo "clean mid" > "$guard_dir/categories-local/mid.txt"
git -C "$guard_dir/categories-local" add mid.txt
git -C "$guard_dir/categories-local" commit -q -m "port from Shadow Realm"
mid_sha=$(git -C "$guard_dir/categories-local" rev-parse --short HEAD)
echo "clean tip" > "$guard_dir/categories-local/tip.txt"
git -C "$guard_dir/categories-local" add tip.txt
git -C "$guard_dir/categories-local" commit -q -m "clean tip message"
run_guard_push "$guard_dir/categories-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
assert_guard_refused "category: intermediate commit message" "$mid_sha" "commit message" "Shadow" "Realm"

# Private file committed and then deleted before push (still sent in git history!).
git -C "$guard_dir/categories-local" reset -q --hard origin/main
echo "SECRET_BODY_MARKER inside shadow realm" > "$guard_dir/categories-local/alpha_secret_file.txt"
git -C "$guard_dir/categories-local" add alpha_secret_file.txt
git -C "$guard_dir/categories-local" commit -q -m "add temp file"
add_sha=$(git -C "$guard_dir/categories-local" rev-parse --short HEAD)
git -C "$guard_dir/categories-local" rm -q alpha_secret_file.txt
git -C "$guard_dir/categories-local" commit -q -m "remove temp file"
del_sha=$(git -C "$guard_dir/categories-local" rev-parse --short HEAD)
run_guard_push "$guard_dir/categories-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
assert_guard_refused "committed-then-deleted (add path)" "$add_sha" "changed path" \
    "alpha_secret_file" "SECRET_BODY_MARKER" "shadow" "realm"
assert_stderr_has "pre-push: refused: $add_sha: added line" "committed-then-deleted (add line)"
assert_stderr_has "pre-push: refused: $del_sha: changed path" "committed-then-deleted (delete path)"

# Evil merge commit adding a forbidden line in the merge itself.
git -C "$guard_dir/categories-local" reset -q --hard origin/main
git -C "$guard_dir/categories-local" checkout -q -b merge-side
echo "clean side" > "$guard_dir/categories-local/side.txt"
git -C "$guard_dir/categories-local" add side.txt
git -C "$guard_dir/categories-local" commit -q -m "clean side"
git -C "$guard_dir/categories-local" checkout -q main
echo "clean main" > "$guard_dir/categories-local/main2.txt"
git -C "$guard_dir/categories-local" add main2.txt
git -C "$guard_dir/categories-local" commit -q -m "clean main"
git -C "$guard_dir/categories-local" merge -q --no-commit merge-side >/dev/null 2>&1
echo "sneaky alpha merge" > "$guard_dir/categories-local/evil.txt"
git -C "$guard_dir/categories-local" add evil.txt
git -C "$guard_dir/categories-local" commit -q -m "clean merge"
merge_sha=$(git -C "$guard_dir/categories-local" rev-parse --short HEAD)
run_guard_push "$guard_dir/categories-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
assert_guard_refused "category: evil merge added line" "$merge_sha" "added line" "sneaky" "alpha" "evil.txt"

# Annotated tag message on an ALREADY-PUSHED clean commit.
git -C "$guard_dir/categories-local" reset -q --hard origin/main
git -C "$guard_dir/categories-local" tag -a v1-msg -m "release notes for alpha" HEAD
tag_msg_sha=$(git -C "$guard_dir/categories-local" rev-parse --short refs/tags/v1-msg)
run_guard_push "$guard_dir/categories-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin v1-msg
assert_guard_refused "category: annotated tag message" "$tag_msg_sha" "tag message" "alpha" "release notes"

# Annotated tagger metadata on an ALREADY-PUSHED clean commit.
GIT_COMMITTER_NAME="Alpha Releaser" git -C "$guard_dir/categories-local" tag -a v1-tagger -m "clean release" HEAD
tag_meta_sha=$(git -C "$guard_dir/categories-local" rev-parse --short refs/tags/v1-tagger)
run_guard_push "$guard_dir/categories-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin v1-tagger
assert_guard_refused "category: annotated tagger metadata" "$tag_meta_sha" "tag metadata" "Alpha" "Releaser"

# 10f. Push shapes: new branch, branch deletion, force push (known & unknown remote OID), tag to unpushed commit, unknown remote.
init_pub_repo shapes

# New branch (remote_oid all-zeros): dirty refused, clean allowed.
git -C "$guard_dir/shapes-local" checkout -q -b feat-dirty
echo "alpha branch leak" > "$guard_dir/shapes-local/f.txt"
git -C "$guard_dir/shapes-local" add f.txt
git -C "$guard_dir/shapes-local" commit -q -m "feat commit"
fsha=$(git -C "$guard_dir/shapes-local" rev-parse --short HEAD)
run_guard_push "$guard_dir/shapes-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin feat-dirty
assert_guard_refused "push shape: new branch dirty" "$fsha" "added line" "alpha"

git -C "$guard_dir/shapes-local" checkout -q main
git -C "$guard_dir/shapes-local" checkout -q -b feat-clean
echo "clean branch" > "$guard_dir/shapes-local/fc.txt"
git -C "$guard_dir/shapes-local" add fc.txt
git -C "$guard_dir/shapes-local" commit -q -m "clean feat"
run_guard_push "$guard_dir/shapes-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin feat-clean
assert_status 0 "push shape: new branch clean"

# Branch deletion (local_oid all-zeros): allowed.
run_guard_push "$guard_dir/shapes-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin --delete feat-clean
assert_status 0 "push shape: branch deletion allowed"

# Force push with remote_oid known locally.
git -C "$guard_dir/shapes-local" checkout -q main
echo "clean v1" > "$guard_dir/shapes-local/fp.txt"
git -C "$guard_dir/shapes-local" add fp.txt
git -C "$guard_dir/shapes-local" commit -q -m "clean v1"
run_guard_push "$guard_dir/shapes-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
assert_status 0 "force push setup"

echo "alpha rewritten" > "$guard_dir/shapes-local/fp.txt"
git -C "$guard_dir/shapes-local" add fp.txt
git -C "$guard_dir/shapes-local" commit -q --amend -m "rewritten commit"
fp_sha=$(git -C "$guard_dir/shapes-local" rev-parse --short HEAD)
run_guard_push "$guard_dir/shapes-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- --force origin main
assert_guard_refused "push shape: force push (known remote OID)" "$fp_sha" "added line" "alpha"

# Force push with remote_oid UNKNOWN locally (another clone pushed a commit we never fetched).
other_clone=$guard_dir/shapes-other
git clone -q "file://$guard_dir/shapes-remote.git" "$other_clone"
git -C "$other_clone" config user.name "Other"
git -C "$other_clone" config user.email "other@localhost"
git -C "$other_clone" config commit.gpgsign false
echo "unfetched remote commit" > "$other_clone/remote-only.txt"
git -C "$other_clone" add remote-only.txt
git -C "$other_clone" commit -q -m "remote-only commit"
git -C "$other_clone" push -q origin main
run_guard_push "$guard_dir/shapes-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- --force origin main
assert_guard_refused "push shape: force push (unknown remote OID)" "$fp_sha" "added line" "alpha"

# Raw blob and tree refs are refused in one line rather than scanned.
clean_blob=$(printf 'completely clean blob\n' | git -C "$guard_dir/shapes-local" hash-object -w --stdin)
clean_tree=$(git -C "$guard_dir/shapes-local" rev-parse 'HEAD^{tree}')
printf 'refs/blobs/clean %s refs/blobs/clean %s\n' \
    "$clean_blob" "0000000000000000000000000000000000000000" > "$guard_dir/raw-blob.in"
run_guard_direct "$guard_dir/shapes-local" "$guard_dir/raw-blob.in" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin "file://$guard_dir/shapes-remote.git"
assert_status 1 "raw blob ref refused"
assert_stderr_has "pre-push: refused:" "raw blob refusal prefix"
assert_stderr_has "blob" "raw blob refusal names object type"
[ "$(grep -c '^pre-push: refused:' "$work/stderr")" -eq 1 ] \
    || fail "raw blob: expected one refusal line (got: $(cat "$work/stderr"))"

printf 'refs/trees/clean %s refs/trees/clean %s\n' \
    "$clean_tree" "0000000000000000000000000000000000000000" > "$guard_dir/raw-tree.in"
run_guard_direct "$guard_dir/shapes-local" "$guard_dir/raw-tree.in" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin "file://$guard_dir/shapes-remote.git"
assert_status 1 "raw tree ref refused"
assert_stderr_has "pre-push: refused:" "raw tree refusal prefix"
assert_stderr_has "tree" "raw tree refusal names object type"
[ "$(grep -c '^pre-push: refused:' "$work/stderr")" -eq 1 ] \
    || fail "raw tree: expected one refusal line (got: $(cat "$work/stderr"))"

# Tag pointing to an unpushed dirty commit (both lightweight and annotated).
git -C "$guard_dir/shapes-local" fetch -q origin
git -C "$guard_dir/shapes-local" reset -q --hard origin/main
echo "alpha under tag" > "$guard_dir/shapes-local/tagged.txt"
git -C "$guard_dir/shapes-local" add tagged.txt
git -C "$guard_dir/shapes-local" commit -q -m "clean commit msg"
tsha=$(git -C "$guard_dir/shapes-local" rev-parse --short HEAD)
git -C "$guard_dir/shapes-local" tag v-light HEAD
git -C "$guard_dir/shapes-local" tag -a v-annot -m "clean tag message" HEAD
run_guard_push "$guard_dir/shapes-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin v-light
assert_guard_refused "push shape: lightweight tag to unpushed dirty commit" "$tsha" "added line" "alpha"
run_guard_push "$guard_dir/shapes-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin v-annot
assert_guard_refused "push shape: annotated tag to unpushed dirty commit" "$tsha" "added line" "alpha"

# Remote whose state isn't known locally (raw file:// URL push of a new branch to an empty bare repo).
# Even though origin/main already has an older dirty commit (simulated via unconfigured seed),
# pushing a new branch based on origin/main to an unknown remote must NOT exclude refs/remotes/origin/main.
unknown_remote=$guard_dir/unknown-remote.git
git init -q --bare -b main "$unknown_remote"
run_guard_push "$guard_dir/shapes-local" -- origin main
assert_status 0 "seed dirty commit onto origin unconfigured"
git -C "$guard_dir/shapes-local" fetch -q origin
git -C "$guard_dir/shapes-local" checkout -q -b unknown-feat
echo "clean on top" > "$guard_dir/shapes-local/clean-top.txt"
git -C "$guard_dir/shapes-local" add clean-top.txt
git -C "$guard_dir/shapes-local" commit -q -m "clean on top"
run_guard_push "$guard_dir/shapes-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- "file://$unknown_remote" unknown-feat
assert_guard_refused "push shape: unknown remote scans full history" "$tsha" "added line" "alpha"

# Repointing origin to an empty repository while refs/remotes/origin/main still points at a dirty
# ancestor must still scan the whole history of a new branch and refuse the leak.
repointed_empty=$guard_dir/repointed-empty.git
git init -q --bare -b main "$repointed_empty"
git -C "$guard_dir/shapes-local" remote set-url origin "file://$repointed_empty"
run_guard_push "$guard_dir/shapes-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin unknown-feat
assert_guard_refused "push shape: repointed origin ignores tracking refs and catches dirty ancestor" "$tsha" "added line" "alpha"
! git -C "$repointed_empty" rev-parse --verify -q refs/heads/unknown-feat >/dev/null \
    || fail "repointed origin accepted dirty ancestor"

# 10g. origin with TWO pushurls: hook runs twice, both runs work.
two_r1=$guard_dir/two-remote1.git
two_r2=$guard_dir/two-remote2.git
two_local=$guard_dir/two-local
git init -q --bare -b main "$two_r1"
git init -q --bare -b main "$two_r2"
git init -q -b main "$two_local"
git -C "$two_local" config user.name "Clean Author"
git -C "$two_local" config user.email "clean@localhost"
git -C "$two_local" config commit.gpgsign false
git -C "$two_local" config core.hooksPath "$guard_hooks"
git -C "$two_local" remote add origin "file://$two_r1"
git -C "$two_local" remote set-url --add --push origin "file://$two_r1"
git -C "$two_local" remote set-url --add --push origin "file://$two_r2"

echo "base clean" > "$two_local/base.txt"
git -C "$two_local" add base.txt
git -C "$two_local" commit -q -m "base clean"
run_guard_push "$two_local" -- -u origin main
assert_status 0 "two-pushurl seed"

# Clean push updates BOTH pushurls.
echo "clean both" > "$two_local/both.txt"
git -C "$two_local" add both.txt
git -C "$two_local" commit -q -m "clean both"
clean_two=$(git -C "$two_local" rev-parse HEAD)
run_guard_push "$two_local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
assert_status 0 "two-pushurl clean push succeeds on both"
[ "$(git -C "$two_r1" rev-parse refs/heads/main)" = "$clean_two" ] || fail "two-pushurl: remote1 not updated"
[ "$(git -C "$two_r2" rev-parse refs/heads/main)" = "$clean_two" ] || fail "two-pushurl: remote2 not updated"

# Dirty push is refused on BOTH pushurls (neither advances).
echo "alpha on both" > "$two_local/dirty.txt"
git -C "$two_local" add dirty.txt
git -C "$two_local" commit -q -m "dirty both"
dirty_two_short=$(git -C "$two_local" rev-parse --short HEAD)
run_guard_push "$two_local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
assert_guard_refused "two-pushurl dirty push refused" "$dirty_two_short" "added line" "alpha"
[ "$(git -C "$two_r1" rev-parse refs/heads/main)" = "$clean_two" ] || fail "two-pushurl: remote1 accepted dirty push"
[ "$(git -C "$two_r2" rev-parse refs/heads/main)" = "$clean_two" ] || fail "two-pushurl: remote2 accepted dirty push"
[ "$(grep -c "pre-push: refused: $dirty_two_short: added line" "$work/stderr")" -eq 2 ] \
    || fail "two-pushurl: expected hook refusal on both pushurls (stderr: $(cat "$work/stderr"))"

# 10h. Accidental git config settings: color.ui=always/color.diff=always and diff.relative=true.
init_pub_repo cfgimmune

# color.ui=always and color.diff=always must not hide diff headers or added lines with ANSI codes.
git -C "$guard_dir/cfgimmune-local" config color.ui always
git -C "$guard_dir/cfgimmune-local" config color.diff always
echo "alpha under color" > "$guard_dir/cfgimmune-local/colored.txt"
git -C "$guard_dir/cfgimmune-local" add colored.txt
git -C "$guard_dir/cfgimmune-local" commit -q -m "clean commit"
color_sha=$(git -C "$guard_dir/cfgimmune-local" rev-parse --short HEAD)
run_guard_push "$guard_dir/cfgimmune-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
assert_guard_refused "config immunity: color.ui=always" "$color_sha" "added line" "alpha" "colored.txt"
git -C "$guard_dir/cfgimmune-local" config --unset color.ui
git -C "$guard_dir/cfgimmune-local" config --unset color.diff

# diff.relative=true when invoked from a subdirectory must not hide files outside that subdirectory.
cfg_base=$(git -C "$guard_dir/cfgimmune-local" rev-parse origin/main)
git -C "$guard_dir/cfgimmune-local" reset -q --hard origin/main
mkdir -p "$guard_dir/cfgimmune-local/sub"
echo "subdir file" > "$guard_dir/cfgimmune-local/sub/ok.txt"
echo "alpha outside subdir" > "$guard_dir/cfgimmune-local/outside.txt"
git -C "$guard_dir/cfgimmune-local" add sub/ok.txt outside.txt
git -C "$guard_dir/cfgimmune-local" commit -q -m "clean commit"
rel_sha=$(git -C "$guard_dir/cfgimmune-local" rev-parse --short HEAD)
rel_full=$(git -C "$guard_dir/cfgimmune-local" rev-parse HEAD)
git -C "$guard_dir/cfgimmune-local" config diff.relative true
printf 'refs/heads/main %s refs/heads/main %s\n' "$rel_full" "$cfg_base" > "$guard_dir/rel.in"
run_guard_direct "$guard_dir/cfgimmune-local/sub" "$guard_dir/rel.in" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin "file://$guard_dir/cfgimmune-remote.git"
git -C "$guard_dir/cfgimmune-local" config --unset diff.relative
assert_guard_refused "config immunity: diff.relative=true" "$rel_sha" "added line" "alpha" "outside.txt"

# 10i. Binary file with NUL bytes must still have its content scanned past NUL bytes.
init_pub_repo binarynul
printf '\x00\x01\x02prefix\x00alpha\x00suffix\n' > "$guard_dir/binarynul-local/payload.bin"
git -C "$guard_dir/binarynul-local" add payload.bin
git -C "$guard_dir/binarynul-local" commit -q -m "add binary payload"
bin_sha=$(git -C "$guard_dir/binarynul-local" rev-parse --short HEAD)
run_guard_push "$guard_dir/binarynul-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
assert_guard_refused "binary file with NUL bytes" "$bin_sha" "added line" "alpha" "payload.bin"

# 10j. Files with -diff, binary, or custom diff driver attributes must still be scanned as text.
init_pub_repo attrs
printf '*.nodiff -diff\n*.binattr binary\n*.cust diff=custom\n' > "$guard_dir/attrs-local/.gitattributes"
git -C "$guard_dir/attrs-local" config diff.custom.command /bin/true
git -C "$guard_dir/attrs-local" config diff.custom.binary true
git -C "$guard_dir/attrs-local" add .gitattributes
git -C "$guard_dir/attrs-local" commit -q -m "add attributes"
run_guard_push "$guard_dir/attrs-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
assert_status 0 "seed .gitattributes"

for attr_file in a.nodiff b.binattr c.cust; do
    git -C "$guard_dir/attrs-local" reset -q --hard origin/main
    echo "hidden alpha content" > "$guard_dir/attrs-local/$attr_file"
    git -C "$guard_dir/attrs-local" add "$attr_file"
    git -C "$guard_dir/attrs-local" commit -q -m "add $attr_file"
    asha=$(git -C "$guard_dir/attrs-local" rev-parse --short HEAD)
    run_guard_push "$guard_dir/attrs-local" \
        "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
        "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
    assert_guard_refused "gitattributes ($attr_file)" "$asha" "added line" "alpha" "$attr_file"
done

# 10k. Multi-word identifier forms (lines, paths, refs) and camel-case single-word terms.
init_pub_repo idforms

# Negative controls: substrings and plurals must still pass clean push.
cat > "$guard_dir/idforms-local/safe.txt" <<'EOF'
alphabet Alphabet AlphabetSoup myAlphabet prealpha alpha2
overshadow realm overshadowRealm shadow realms shadowRealms shadow-realms
zorblaxed unzorblax
EOF
git -C "$guard_dir/idforms-local" add safe.txt
git -C "$guard_dir/idforms-local" commit -q -m "clean identifiers"
run_guard_push "$guard_dir/idforms-local" \
    "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
assert_status 0 "idforms allows non-matching words and camel-case Alphabet"

# Multi-word Shadow Realm as id in added lines, changed paths, and ref names.
for form in shadow-realm shadow_realm shadow.realm shadow/realm ShadowRealm shadowRealm; do
    # Added line
    git -C "$guard_dir/idforms-local" reset -q --hard origin/main
    printf 'id = %s\n' "$form" > "$guard_dir/idforms-local/item.txt"
    git -C "$guard_dir/idforms-local" add item.txt
    git -C "$guard_dir/idforms-local" commit -q -m "clean msg"
    fsha=$(git -C "$guard_dir/idforms-local" rev-parse --short HEAD)
    run_guard_push "$guard_dir/idforms-local" \
        "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
        "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
    assert_guard_refused "idform line ($form)" "$fsha" "added line" "$form" "item.txt"

    # Changed path (clean body, identifier in path)
    git -C "$guard_dir/idforms-local" reset -q --hard origin/main
    mkdir -p "$guard_dir/idforms-local/dir/$form"
    echo "clean body" > "$guard_dir/idforms-local/dir/$form/data.txt"
    git -C "$guard_dir/idforms-local" add "dir/$form/data.txt"
    git -C "$guard_dir/idforms-local" commit -q -m "clean msg"
    psha=$(git -C "$guard_dir/idforms-local" rev-parse --short HEAD)
    run_guard_push "$guard_dir/idforms-local" \
        "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
        "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
    assert_guard_refused "idform path ($form)" "$psha" "changed path" "$form"

    # Ref name (on already-pushed clean commit)
    git -C "$guard_dir/idforms-local" reset -q --hard origin/main
    run_guard_push "$guard_dir/idforms-local" \
        "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
        "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin "HEAD:refs/heads/$form"
    assert_guard_refused "idform ref ($form)" "ref" "ref name" "$form"
done

# One-word term as part of a camel-case name in lines, paths, and ref names.
for camel in ZorblaxTown myZorblax myZorblaxTown XMLZorblax ZorblaxHTTP AlphaTown myAlpha; do
    git -C "$guard_dir/idforms-local" reset -q --hard origin/main
    printf 'fn %s() {}\n' "$camel" > "$guard_dir/idforms-local/camel.txt"
    git -C "$guard_dir/idforms-local" add camel.txt
    git -C "$guard_dir/idforms-local" commit -q -m "clean msg"
    csha=$(git -C "$guard_dir/idforms-local" rev-parse --short HEAD)
    run_guard_push "$guard_dir/idforms-local" \
        "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
        "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
    assert_guard_refused "camel line ($camel)" "$csha" "added line" "$camel" "camel.txt"
done

for camel_ref in ZorblaxTown myZorblax; do
    git -C "$guard_dir/idforms-local" reset -q --hard origin/main
    mkdir -p "$guard_dir/idforms-local/mod"
    echo "clean body" > "$guard_dir/idforms-local/mod/$camel_ref.rs"
    git -C "$guard_dir/idforms-local" add "mod/$camel_ref.rs"
    git -C "$guard_dir/idforms-local" commit -q -m "clean msg"
    csha=$(git -C "$guard_dir/idforms-local" rev-parse --short HEAD)
    run_guard_push "$guard_dir/idforms-local" \
        "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
        "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin main
    assert_guard_refused "camel path ($camel_ref)" "$csha" "changed path" "$camel_ref"

    git -C "$guard_dir/idforms-local" reset -q --hard origin/main
    run_guard_push "$guard_dir/idforms-local" \
        "MORK_PRIVATE_CONTENT_URL=$guard_priv_url" \
        "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin "HEAD:refs/heads/$camel_ref"
    assert_guard_refused "camel ref ($camel_ref)" "ref" "ref name" "$camel_ref"
done

# 10l. mise x failure (untrusted checkout config, broken config): refuses with one line saying why and what to do,
# without leaking any private value from config.
init_pub_repo misefail
untrusted_home=$guard_dir/untrusted-home
mkdir -p "$untrusted_home/.config/mise" "$untrusted_home/.local/share/mise" \
    "$untrusted_home/.cache/mise" "$untrusted_home/.local/state/mise"
cat > "$untrusted_home/.config/mise/config.toml" <<EOF
[settings]
paranoid = true

[env]
MORK_PRIVATE_CONTENT_URL = "$guard_priv_url"
MORK_PRIVATE_CONTENT_DIR = "$guard_priv"
EOF
cat > "$guard_dir/misefail-local/mise.toml" <<'EOF'
[env]
MORK_UNTESTED_MARKER = "1"
EOF
git -C "$guard_dir/misefail-local" add mise.toml
git -C "$guard_dir/misefail-local" commit -q -m "add untrusted mise.toml"

run_guard_mise "$untrusted_home" \
    "MISE_TRUSTED_CONFIG_PATHS=$untrusted_home" \
    -- git -C "$guard_dir/misefail-local" push origin main
[ "$status" -ne 0 ] || fail "untrusted mise.toml: push unexpectedly succeeded"
assert_stderr_has "pre-push: refused:" "untrusted mise.toml refusal prefix"
assert_stderr_has "mise trust" "untrusted mise.toml tells what to do"
assert_stderr_lacks "privvault" "untrusted mise.toml leaks no private URL"
assert_stderr_lacks "mise ERROR" "untrusted mise.toml prints no raw mise stderr"
[ "$(grep -c '^pre-push: refused:' "$work/stderr")" -eq 1 ] \
    || fail "untrusted mise.toml: expected exactly one refusal line (got: $(cat "$work/stderr"))"

# Broken mise config containing a private token must also print one line and never leak the token.
broken_home=$guard_dir/broken-home
mkdir -p "$broken_home/.config/mise" "$broken_home/.local/share/mise" \
    "$broken_home/.cache/mise" "$broken_home/.local/state/mise"
cat > "$broken_home/.config/mise/config.toml" <<'EOF'
[env]
MORK_PRIVATE_CONTENT_URL = "ssh://broken-secret-token-77777
EOF
run_guard_mise "$broken_home" \
    "MISE_TRUSTED_CONFIG_PATHS=$broken_home:$guard_dir/misefail-local" \
    -- git -C "$guard_dir/misefail-local" push origin main
[ "$status" -ne 0 ] || fail "broken mise config: push unexpectedly succeeded"
assert_stderr_has "pre-push: refused:" "broken mise config refusal prefix"
assert_stderr_has "mise doctor" "broken mise config tells what to do"
assert_stderr_lacks "broken-secret-token-77777" "broken mise config leaks no private value"
assert_stderr_lacks "mise ERROR" "broken mise config prints no raw mise stderr"
[ "$(grep -c '^pre-push: refused:' "$work/stderr")" -eq 1 ] \
    || fail "broken mise config: expected exactly one refusal line (got: $(cat "$work/stderr"))"

# After trusting the checkout config as advised, the clean push succeeds.
run_guard_mise "$untrusted_home" -- mise -C "$guard_dir/misefail-local" trust
assert_status 0 "untrusted mise.toml: mise trust"
run_guard_mise "$untrusted_home" -- git -C "$guard_dir/misefail-local" push origin main
assert_status 0 "untrusted mise.toml: clean push succeeds after mise trust"

# 10m. Both hooks as mise-tasks/hooks installs them in the clone's shared folder, used from a linked
# worktree on an older commit without content/private.pin or .githooks.
wt_remote=$guard_dir/wt-remote.git
wt_main=$guard_dir/wt-main
wt_linked=$guard_dir/wt-linked
git init -q --bare -b main "$wt_remote"
git init -q -b main "$wt_main"
git -C "$wt_main" config user.name "Clean Author"
git -C "$wt_main" config user.email "clean@localhost"
git -C "$wt_main" config commit.gpgsign false
git -C "$wt_main" remote add origin "file://$wt_remote"

# Older commit: has neither content/private.pin nor .githooks.
echo "older base" > "$wt_main/readme.txt"
git -C "$wt_main" add readme.txt
git -C "$wt_main" commit -q -m "older commit before guard"
wt_old_commit=$(git -C "$wt_main" rev-parse HEAD)

# Newer commit on main checkout holds .githooks.
mkdir -p "$wt_main/.githooks"
cp "$guard_hook" "$wt_main/.githooks/pre-push"
cp "$here/.githooks/pre-commit" "$wt_main/.githooks/pre-commit"
chmod +x "$wt_main/.githooks/pre-push" "$wt_main/.githooks/pre-commit"
git -C "$wt_main" add .githooks
git -C "$wt_main" commit -q -m "add the hooks on main"
run_guard_push "$wt_main" -- -u origin main
assert_status 0 "wt seed remote"

# run_hooks <expected status> <label> [ENV=VAL...] -- [args...]: runs the installer from $hooks_from.
hooks_from=$wt_main
run_hooks() {
    local expected=$1 label=$2
    shift 2
    local env_args=()
    while [ "$1" != "--" ]; do
        env_args+=("$1")
        shift
    done
    shift
    run_guard_mise "$fake_home" "${env_args[@]}" -- env -C "$hooks_from" "$here/mise-tasks/hooks" "$@"
    [ "$status" -eq "$expected" ] \
        || fail "hooks: $label: expected exit $expected, got $status (stderr: $(cat "$work/stderr"))"
}
wt_hooks=$wt_main/.git/hooks
wt_configured=MORK_PRIVATE_CONTENT_DIR=$guard_priv

# A clone that knows no private content gets the commit check alone, in front of which a hook of
# dev-proc's that is there already still runs.
run_hooks 1 "check of a clone without hooks" -- --check
assert_stderr_has "not installed in this clone: pre-commit; to install: mise run hooks" "hooks: none installed"
cat > "$wt_hooks/pre-commit" <<EOF
#!/bin/sh
# installed by dev-proc
echo "dev-proc: \$PWD" >> "$guard_dir/checks"
[ ! -e "$guard_dir/dev-proc-fails" ]
EOF
chmod +x "$wt_hooks/pre-commit"
cp -p "$wt_hooks/pre-commit" "$guard_dir/dev-procs-hook"

# refused_whole <label> <said>: with something in the way of one hook neither is installed, what
# is there stays as it is, and the command says what to do.
refused_whole() {
    local before
    before=$(cd "$wt_hooks" && ls -l && cat pre-* 2>/dev/null)
    run_hooks 1 "$1" "$wt_configured" -- pre-commit pre-push
    assert_stderr_has "$2" "hooks: $1"
    assert_stderr_has "hooks: nothing installed" "hooks: $1"
    [ "$(cd "$wt_hooks" && ls -l && cat pre-* 2>/dev/null)" = "$before" ] || fail "hooks: $1: something was changed"
    run_hooks 1 "check: $1" "$wt_configured" -- --check
    assert_stderr_has "$2" "hooks: check: $1"
}

# Somebody else's hook, even one that ends with the call, which it may never reach.
printf '#!/bin/sh\nexit 0\nMORK_PRE_PUSH_REQUIRED=1 %s "$@"\n' "$wt_main/.githooks/pre-push" > "$wt_hooks/pre-push"
chmod +x "$wt_hooks/pre-push"
refused_whole "another's hook" "$wt_hooks/pre-push is somebody else's"
rm -f -- "$wt_hooks/pre-push"
# Not even dev-proc's may run before the guard, as it could read what git says is pushed.
cp -p "$guard_dir/dev-procs-hook" "$wt_hooks/pre-push"
refused_whole "a pre-push of dev-proc's" "$wt_hooks/pre-push is somebody else's"
rm -f -- "$wt_hooks/pre-push"
ln -s "$guard_dir/dev-procs-hook" "$wt_hooks/pre-push"
refused_whole "a linked hook" "$wt_hooks/pre-push is somebody else's"
rm -f -- "$wt_hooks/pre-push"
echo "kept" > "$guard_dir/not-a-hook"
ln -s "$guard_dir/not-a-hook" "$wt_hooks/pre-commit.dev-proc"
refused_whole "a link where dev-proc's hook goes" "$wt_hooks/pre-commit.dev-proc is in the way"
[ "$(cat "$guard_dir/not-a-hook")" = kept ] || fail "hooks: the file a link names was written"
rm -f -- "$wt_hooks/pre-commit.dev-proc"
chmod -x "$wt_hooks/pre-commit"
refused_whole "dev-proc's hook switched off" "$wt_hooks/pre-commit is dev-proc's and switched off"
chmod +x "$wt_hooks/pre-commit"
mv "$wt_main/.githooks/pre-push" "$guard_dir/pre-push-aside"
mkdir "$wt_main/.githooks/pre-push"
refused_whole "a folder where the hook should be" "the main checkout has no .githooks/pre-push"
rmdir "$wt_main/.githooks/pre-push"
mv "$guard_dir/pre-push-aside" "$wt_main/.githooks/pre-push"

# An older copy of dev-proc's hook gives way to this one, and a second name of it keeps the older.
{ cat "$guard_dir/dev-procs-hook"; echo "# older"; } > "$guard_dir/dev-procs-older"
chmod +x "$guard_dir/dev-procs-older"
ln "$guard_dir/dev-procs-older" "$wt_hooks/pre-commit.dev-proc"
run_hooks 0 "unconfigured clone, the hook named twice" -- pre-commit pre-commit
cmp -s "$wt_hooks/pre-commit.dev-proc" "$guard_dir/dev-procs-hook" || fail "hooks: dev-proc's hook was not kept"
[ "$(tail -n 1 "$guard_dir/dev-procs-older")" = "# older" ] || fail "hooks: a file's second name was written into"
[ ! -e "$wt_hooks/pre-push" ] || fail "hooks: an unconfigured clone got the push guard"
run_hooks 0 "check of an unconfigured clone" -- --check
run_hooks 0 "a second time" --
[ -z "$(cat "$work/stdout")" ] || fail "hooks: installed again what was there: $(cat "$work/stdout")"

# A linked worktree on the older commit (no .githooks, no content/private.pin). From then on
# neither of the two knows what is set for the other, so neither says that no guard is needed.
git -C "$wt_main" worktree add -q -b old-branch "$wt_linked" "$wt_old_commit"
[ ! -e "$wt_linked/.githooks" ] && [ ! -e "$wt_linked/content/private.pin" ] \
    || fail "linked worktree unexpectedly has .githooks or content/private.pin"
for hooks_from in "$wt_main" "$wt_linked"; do
    run_hooks 1 "one of several worktrees, unconfigured" -- --check
    assert_stderr_has "name the hooks: pre-commit, and pre-push too" "hooks: one of several, unconfigured"
done
run_hooks 0 "one of several worktrees, the hook named" -- --check pre-commit

# Once it knows it, the guard is missing. core.hooksPath hides the shared folder, for all worktrees
# or for one of them: the guard goes in all the same, and the command says what to unset.
run_hooks 1 "check without the guard" "$wt_configured" -- --check
assert_stderr_has "not installed in this clone: pre-push;" "hooks: guard missing"
git -C "$wt_main" config core.hooksPath .githooks
run_hooks 1 "core.hooksPath set" "$wt_configured" --
assert_stderr_has "git config --local --unset-all core.hooksPath" "hooks: core.hooksPath set"
[ "$(grep -c 'core.hooksPath is' "$work/stderr")" -eq 1 ] || fail "hooks: core.hooksPath said more than once"
git -C "$wt_main" config --local --unset-all core.hooksPath
run_hooks 0 "check with both installed" "$wt_configured" -- --check
# One that was changed since counts as missing, and is written anew.
# The guard is asked after from then on, also where no private content is seen.
run_hooks 0 "check of an installed guard, unconfigured" -- --check
sed -i 's/^MORK_PRE_PUSH_REQUIRED=1 //' "$wt_hooks/pre-push"
run_hooks 1 "check of a changed guard" -- --check
assert_stderr_has "not installed in this clone: pre-push;" "hooks: changed guard"
run_hooks 0 "a changed guard written anew" "$wt_configured" --
git -C "$wt_main" config extensions.worktreeConfig true
git -C "$wt_main" config --worktree core.hooksPath .githooks
# hooks_path_unset <label>: --check finds a core.hooksPath, and what it says to do is enough.
hooks_path_unset() {
    run_hooks 1 "$1" "$wt_configured" -- --check
    assert_stderr_has "core.hooksPath is " "hooks: $1"
    (cd "$wt_linked" && eval "$(sed -n 's/^.*; to use the hooks there: //p' "$work/stderr")") \
        || fail "hooks: $1: what it said to do failed"
    run_hooks 0 "$1, unset as it said" "$wt_configured" -- --check
}
hooks_path_unset "core.hooksPath of another worktree"
# One that differs from the shared folder by a line break alone is another folder.
git -C "$wt_main" config core.hooksPath "$wt_hooks"$'\n'
run_hooks 1 "core.hooksPath with a line break" "$wt_configured" -- --check
git -C "$wt_main" config --local --unset-all core.hooksPath
# A worktree with a line break and a last space in its name, moved without git being told, still
# commits and pushes.
wt_odd=$guard_dir/$'wt odd\nname '
git -C "$wt_main" worktree add -q --detach "$wt_odd" "$wt_old_commit"
git -C "$wt_odd" config --worktree core.hooksPath .githooks
mv "$wt_odd" "$guard_dir/wt-moved"
hooks_path_unset "core.hooksPath of a worktree moved by hand"
rm -rf -- "$guard_dir/wt-moved"
git -C "$wt_main" worktree prune

# An installed hook whose main checkout has gone back to before it says so, as nothing would run.
git -C "$wt_main" checkout -q --detach "$wt_old_commit"
run_hooks 1 "check with the main checkout on an older commit" "$wt_configured" -- --check
assert_stderr_has "the main checkout has no .githooks/pre-push" "hooks: main checkout too old"
git -C "$wt_main" checkout -q main
run_hooks 0 "check with the main checkout back" "$wt_configured" -- --check

# wt_commit <message>: commits in the linked worktree with a mise that notes the check it is asked for.
check_bin=$guard_dir/check-bin
mkdir -p "$check_bin"
cat > "$check_bin/mise" <<EOF
#!/usr/bin/env bash
echo "mise \$*: \$PWD" >> "$guard_dir/checks"
[ ! -e "$guard_dir/check-fails" ]
EOF
chmod +x "$check_bin/mise"
wt_commit() {
    PATH="$check_bin:$PATH" git -C "$wt_linked" commit -q -m "$1"
}

# Clean push from linked worktree with MORK_PRIVATE_CONTENT_DIR set succeeds.
echo "clean worktree change" > "$wt_linked/ok.txt"
git -C "$wt_linked" add ok.txt
for wt_failing in check-fails dev-proc-fails; do
    touch "$guard_dir/$wt_failing"
    ! wt_commit "refused" || fail "$wt_failing did not stop a commit in the linked worktree"
    rm -f -- "$guard_dir/$wt_failing"
done
: > "$guard_dir/checks"
wt_commit "clean worktree commit"
[ "$(cat "$guard_dir/checks")" = "dev-proc: $wt_linked"$'\n'"mise run check: $wt_linked" ] \
    || fail "a commit in the linked worktree ran other checks: $(cat "$guard_dir/checks")"
run_guard_push "$wt_linked" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin old-branch
assert_status 0 "linked worktree without pin/hook: clean push succeeds"

# Dirty push from linked worktree with MORK_PRIVATE_CONTENT_DIR set is refused.
echo "ZorblaxTown leak in old worktree" > "$wt_linked/leak.txt"
git -C "$wt_linked" add leak.txt
wt_commit "clean msg"
wt_leak_sha=$(git -C "$wt_linked" rev-parse --short HEAD)
run_guard_push "$wt_linked" \
    "MORK_PRIVATE_CONTENT_DIR=$guard_priv" -- origin old-branch
assert_guard_refused "linked worktree without pin/hook: dirty push refused" "$wt_leak_sha" "added line" \
    "ZorblaxTown" "Zorblax" "leak.txt"

# Installed guard with MORK_PRE_PUSH_REQUIRED=1 must refuse when settings live only in the other
# worktree's mise.local.toml (not visible to this linked worktree), without injecting the dir.
wt_empty_home=$guard_dir/wt-empty-home
mkdir -p "$wt_empty_home/.config/mise" "$wt_empty_home/.local/share/mise" \
    "$wt_empty_home/.cache/mise" "$wt_empty_home/.local/state/mise"
: > "$wt_empty_home/.config/mise/config.toml"
cat > "$wt_main/mise.local.toml" <<EOF
[env]
MORK_PRIVATE_CONTENT_DIR = "$guard_priv"
EOF
run_guard_mise "$wt_empty_home" \
    "MISE_TRUSTED_CONFIG_PATHS=$wt_empty_home:$wt_main:$wt_linked" \
    -- git -C "$wt_linked" push origin HEAD:refs/heads/test-other-wt
[ "$status" -ne 0 ] || fail "required guard (settings only in other worktree): push unexpectedly succeeded"
assert_stderr_has "pre-push: refused:" "required guard (other worktree) refusal prefix"
assert_stderr_has "MORK_PRIVATE_CONTENT_DIR" "required guard (other worktree) names missing setting"
assert_stderr_has "config.toml" "required guard (other worktree) tells how to set it"
[ "$(grep -c '^pre-push: refused:' "$work/stderr")" -eq 1 ] \
    || fail "required guard (other worktree): expected one refusal line (got: $(cat "$work/stderr"))"
! git -C "$wt_remote" rev-parse --verify -q refs/heads/test-other-wt >/dev/null \
    || fail "required guard (other worktree): leak was pushed"

# Installed guard with MORK_PRE_PUSH_REQUIRED=1 must also refuse when mise is absent from PATH
# (even if global mise config holds the private settings), without injecting the dir.
# A folder that holds mise beside other tools (such as /usr/bin with git) is replaced in place
# by a scratch folder linking everything in it except mise.
nomise_path=""
nomise_idx=0
IFS=':' read -r -a _path_parts <<< "$PATH"
for _p in "${_path_parts[@]}"; do
    [ -n "$_p" ] || continue
    if [ -f "$_p/mise" ] && [ -x "$_p/mise" ]; then
        _src_dir=$(cd "$_p" && pwd)
        _src_dir=${_src_dir%/}
        _shadow=$guard_dir/nomise-bin-$nomise_idx
        nomise_idx=$((nomise_idx + 1))
        mkdir -p "$_shadow"
        (
            shopt -s nullglob dotglob
            _entries=()
            for _entry in "$_src_dir"/*; do
                _name=${_entry##*/}
                [ "$_name" != "." ] && [ "$_name" != ".." ] && [ "$_name" != "mise" ] || continue
                _entries+=("$_entry")
            done
            for ((_i = 0; _i < ${#_entries[@]}; _i += 1000)); do
                ln -s -- "${_entries[@]:_i:1000}" "$_shadow/"
            done
        )
        _p=$_shadow
    fi
    nomise_path=${nomise_path:+$nomise_path:}$_p
done
! PATH="$nomise_path" command -v mise >/dev/null 2>&1 || fail "failed to build PATH without mise"
PATH="$nomise_path" command -v git >/dev/null 2>&1 || fail "failed to keep git on PATH without mise"
run_guard_mise "$mise_home" "PATH=$nomise_path" \
    -- git -C "$wt_linked" push origin HEAD:refs/heads/test-no-mise
[ "$status" -ne 0 ] || fail "required guard (no mise on PATH): push unexpectedly succeeded"
assert_stderr_has "pre-push: refused:" "required guard (no mise) refusal prefix"
assert_stderr_has "mise" "required guard (no mise) explains mise missing"
assert_stderr_has "PATH" "required guard (no mise) tells how to fix PATH"
[ "$(grep -c '^pre-push: refused:' "$work/stderr")" -eq 1 ] \
    || fail "required guard (no mise): expected one refusal line (got: $(cat "$work/stderr"))"
! git -C "$wt_remote" rev-parse --verify -q refs/heads/test-no-mise >/dev/null \
    || fail "required guard (no mise): leak was pushed"

git -C "$wt_main" worktree remove -f "$wt_linked"

exit "$failed"
