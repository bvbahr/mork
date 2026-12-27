#!/usr/bin/env bash
# Proves private-content fetching, caching, local-clone workflows, merged typechecking,
# compilation, error redaction and play wiring on isolated scratch file:// repositories.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

# Never consult host-local private configuration during tests, nor how strict the caller wants the
# push guard: an installed one has to ask for that itself.
unset MORK_PRIVATE_CONTENT_URL MORK_PRIVATE_CONTENT_DIR MORK_PRIVATE_CONTENT_PIN MORK_PRE_PUSH_REQUIRED

mkdir -p "$run_dir"
work=$(mktemp -d "$run_dir/private-content-test.XXXXXX")
remove_on_exit "$work"
trap 'exit 130' INT
trap 'exit 143' TERM

failed=0
task=$here/mise-tasks/private-content
test_build=$work/build
test_out=$work/out
mkdir -p "$test_build" "$test_out"

fail() {
    echo "private-content-test: $*" >&2
    failed=1
}

# run_task [ENV=VAL...] -- <args...>: runs mise-tasks/private-content isolated from host config,
# capturing stdout to $work/stdout, stderr to $work/stderr, and exit status in $status.
run_task() {
    local env_args=()
    while [ "$#" -gt 0 ] && [ "$1" != "--" ]; do
        env_args+=("$1")
        shift
    done
    [ "${1:-}" = "--" ] && shift
    status=0
    env -u MORK_PRIVATE_CONTENT_URL -u MORK_PRIVATE_CONTENT_DIR -u MORK_PRIVATE_CONTENT_PIN \
        MORK_BUILD="$test_build" MORK_OUT="$test_out" CARGO_TARGET_DIR="$cargo_dir" \
        MORK_RUN_DIR="$work/run" "${env_args[@]}" \
        "$task" "$@" > "$work/stdout" 2> "$work/stderr" || status=$?
}

assert_status() {
    local want=$1 label=$2
    if [ "$status" -ne "$want" ]; then
        fail "$label: exited $status, want $want (stderr: $(cat "$work/stderr"))"
    fi
}

assert_stderr_has() {
    local needle=$1 label=$2
    if ! grep -Fq -- "$needle" "$work/stderr"; then
        fail "$label: stderr missing '$needle' (got: $(cat "$work/stderr"))"
    fi
}

assert_stderr_lacks() {
    local needle=$1 label=$2
    if grep -Fq -- "$needle" "$work/stderr"; then
        fail "$label: stderr leaked '$needle' (got: $(cat "$work/stderr"))"
    fi
}

# 1. Missing and malformed pins exit 2.
if [ ! -f "$here/content/private.pin" ]; then
    run_task -- fetch
    assert_status 2 "default missing content/private.pin on fetch"
    run_task -- check alpha
    assert_status 2 "default missing content/private.pin on check"
    run_task -- play alpha base
    assert_status 2 "default missing content/private.pin on play"
fi

run_task "MORK_PRIVATE_CONTENT_PIN=$work/missing.pin" -- fetch
assert_status 2 "explicit missing pin"

bad_pin=$work/bad.pin
for case_spec in \
    "empty:" \
    "short:0123456789abcdef0123456789abcdef0123456" \
    "long:0123456789abcdef0123456789abcdef012345678" \
    "upper:0123456789ABCDEF0123456789abcdef01234567" \
    "garbage:0123456789abcdef0123456789abcdef01234567 extra"; do
    label=${case_spec%%:*}
    content=${case_spec#*:}
    if [ -z "$content" ]; then
        : > "$bad_pin"
    else
        printf '%s\n' "$content" > "$bad_pin"
    fi
    run_task "MORK_PRIVATE_CONTENT_PIN=$bad_pin" -- fetch
    assert_status 2 "malformed pin ($label)"
done

printf '%s\n%s\n' "0123456789abcdef0123456789abcdef01234567" "0123456789abcdef0123456789abcdef01234567" > "$bad_pin"
run_task "MORK_PRIVATE_CONTENT_PIN=$bad_pin" -- fetch
assert_status 2 "malformed pin (two lines)"

printf '%s\n\n' "0123456789abcdef0123456789abcdef01234567" > "$bad_pin"
run_task "MORK_PRIVATE_CONTENT_PIN=$bad_pin" -- fetch
assert_status 2 "malformed pin (trailing blank line)"

# 2. Build a scratch bare private repository with two games (alpha, beta) and two commits so sha1
# is a non-tip commit that exercises the shallow-fetch -> full-fetch fallback.
secret_token=secret-private-url-token-98765
bare_repo=$work/remote-$secret_token.git
seed_clone=$work/seed
git init -q --bare -b main "$bare_repo"
# Disable direct SHA1-in-want so Step 4's protocol v0 fetch must take the full-fetch fallback.
git -C "$bare_repo" config uploadpack.allowReachableSHA1InWant false
git -C "$bare_repo" config uploadpack.allowAnySHA1InWant false
git -C "$bare_repo" config uploadpack.allowTipSHA1InWant false
git init -q -b main "$seed_clone"
git -C "$seed_clone" config user.name test-author
git -C "$seed_clone" config user.email test-author@localhost
git -C "$seed_clone" config commit.gpgsign false
git -C "$seed_clone" remote add origin "file://$bare_repo"

printf '%s\n' '{"type":"module","private":true}' > "$seed_clone/package.json"
printf '%s\n' '# scratch deny terms' '' 'alpha' 'beta' > "$seed_clone/.mork-deny"

mkdir -p "$seed_clone/alpha/lib" "$seed_clone/alpha/packs" "$seed_clone/alpha/sets" \
    "$seed_clone/alpha/notes" "$seed_clone/alpha/tools" \
    "$seed_clone/beta/packs" "$seed_clone/beta/sets" \
    "$seed_clone/badtype/packs" "$seed_clone/badtype/sets" \
    "$seed_clone/red-fox/packs" "$seed_clone/red-fox/sets" \
    "$seed_clone/red/packs" "$seed_clone/red/sets"

cat > "$seed_clone/alpha/lib/alpha_helper.ts" <<'EOF'
export function mergeContent<A extends Record<string, unknown>, B extends Record<string, unknown>>(
  a: A,
  b: B,
): A & B {
  return { ...a, ...b };
}
EOF

cat > "$seed_clone/alpha/packs/alpha.pack.ts" <<'EOF'
import deadvox from './mork.deadvox.ts';

export default deadvox;
EOF

cat > "$seed_clone/alpha/sets/base.content.ts" <<'EOF'
import alphaPack from '../packs/alpha.pack.ts';
import { mergeContent } from '../lib/alpha_helper.ts';
import common from './common.ts';

export default mergeContent(alphaPack, common);
EOF

cat > "$seed_clone/alpha/sets/alt.content.ts" <<'EOF'
import alphaPack from '../packs/alpha.pack.ts';
import common from './common.ts';

export default { ...alphaPack, ...common };
EOF

# Unstrippable and ill-typed TypeScript outside {packs,sets,lib} must be ignored by both tsc and evaluate.mjs.
cat > "$seed_clone/alpha/notes/throwaway.ts" <<'EOF'
import fs from 'node:fs';
export enum NonErasable { A = 1 }
export const broken: number = 'not a number';
export const unusedFs = fs;
EOF

cat > "$seed_clone/alpha/tools/scratch.ts" <<'EOF'
export enum ToolEnum { X = 1 }
export const badType: boolean = 123;
EOF

cat > "$seed_clone/beta/packs/beta.pack.ts" <<'EOF'
import deadvox from './mork.deadvox.ts';

export default deadvox;
EOF

cat > "$seed_clone/beta/sets/main.content.ts" <<'EOF'
import betaPack from '../packs/beta.pack.ts';
import common from './common.ts';

export default { ...betaPack, ...common };
EOF

# Type-invalid but runtime-valid after type stripping: proves tsc (not evaluate.mjs) refuses it.
cat > "$seed_clone/badtype/packs/badtype.pack.ts" <<'EOF'
import deadvox from './mork.deadvox.ts';

export const badCount: number = 'not a number';
export default deadvox;
EOF

cat > "$seed_clone/badtype/sets/base.content.ts" <<'EOF'
import badPack, { badCount } from '../packs/badtype.pack.ts';
import common from './common.ts';

void badCount;
export default { ...badPack, ...common };
EOF

cat > "$seed_clone/red-fox/packs/rf.pack.ts" <<'EOF'
import deadvox from './mork.deadvox.ts';

export default deadvox;
EOF

cat > "$seed_clone/red-fox/sets/base.content.ts" <<'EOF'
import rfPack from '../packs/rf.pack.ts';
import common from './common.ts';

export default { ...rfPack, ...common };
EOF

cat > "$seed_clone/red/packs/r.pack.ts" <<'EOF'
import deadvox from './mork.deadvox.ts';

export default deadvox;
EOF

cat > "$seed_clone/red/sets/fox-base.content.ts" <<'EOF'
import rPack from '../packs/r.pack.ts';
import common from './common.ts';

export default { ...rPack, ...common };
EOF

git -C "$seed_clone" add -A
git -C "$seed_clone" commit -q -m "initial private games"
sha1=$(git -C "$seed_clone" rev-parse HEAD)

cat > "$seed_clone/alpha/sets/extra.content.ts" <<'EOF'
import alphaPack from '../packs/alpha.pack.ts';
import common from './common.ts';

export default { ...alphaPack, ...common };
EOF
git -C "$seed_clone" add -A
git -C "$seed_clone" commit -q -m "second private commit"
sha2=$(git -C "$seed_clone" rev-parse HEAD)
git -C "$seed_clone" push -q origin main

pin_file=$work/private.pin
printf '%s\n' "$sha1" > "$pin_file"

# 3. Missing MORK_PRIVATE_CONTENT_URL on cache miss exits 2.
run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" -- fetch
assert_status 2 "missing MORK_PRIVATE_CONTENT_URL on cache miss"
assert_stderr_has "MORK_PRIVATE_CONTENT_URL" "missing URL message"

# 4. Fetch non-tip sha1 with protocol.version=0 (unadvertised SHA1 refused -> full-fetch fallback),
# verify the fallback ran, .git was stripped, and the tree matches sha1.
v0_gitconfig=$work/v0.gitconfig
printf '[protocol]\n\tversion = 0\n' > "$v0_gitconfig"
real_git=$(command -v git)
trace_git_dir=$work/trace-git
fetch_trace=$work/fetch.trace
mkdir -p "$trace_git_dir"
: > "$fetch_trace"
cat > "$trace_git_dir/git" <<EOF
#!/usr/bin/env bash
rc=0
"$real_git" "\$@" || rc=\$?
printf 'rc=%d %s\n' "\$rc" "\$*" >> "$fetch_trace"
exit "\$rc"
EOF
chmod +x "$trace_git_dir/git"
run_task "PATH=$trace_git_dir:$PATH" "GIT_CONFIG_GLOBAL=$v0_gitconfig" \
    "MORK_PRIVATE_CONTENT_PIN=$pin_file" "MORK_PRIVATE_CONTENT_URL=file://$bare_repo" -- fetch
assert_status 0 "fetch non-tip sha1"
grep -Eq "^rc=[1-9][0-9]* .*fetch -q --depth 1 -- .* $sha1$" "$fetch_trace" \
    || fail "shallow fetch did not fail before fallback (trace: $(cat "$fetch_trace"))"
grep -Eq "^rc=0 .*fetch -q -- .*\+refs/heads/\*:refs/remotes/origin/\*" "$fetch_trace" \
    || fail "full-fetch fallback was not reached (trace: $(cat "$fetch_trace"))"
fetched=$(cat "$work/stdout")
want_cache=$test_build/private-content/$sha1
[ "$fetched" = "$want_cache" ] || fail "fetch printed '$fetched', want '$want_cache'"
[ -d "$want_cache/alpha/sets" ] || fail "cached sha1 missing alpha/sets"
[ ! -e "$want_cache/.git" ] || fail "cached sha1 still has .git"
[ ! -e "$want_cache/alpha/sets/extra.content.ts" ] || fail "cached sha1 checked out sha2 instead of sha1"

# 5. Cache hit succeeds even with MORK_PRIVATE_CONTENT_URL unset.
run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" -- fetch
assert_status 0 "cache hit without URL"
[ "$(cat "$work/stdout")" = "$want_cache" ] || fail "cache hit printed wrong path"

# 6. check alpha --pinned and check beta --pinned (beta has no lib/ directory; alpha has broken notes/tools TS).
run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" -- check alpha --pinned
assert_status 0 "check alpha --pinned"
[ -d "$test_out/private-content/alpha/base" ] || fail "alpha/base not compiled"
[ -d "$test_out/private-content/alpha/alt" ] || fail "alpha/alt not compiled"
[ ! -d "$test_out/private-content/alpha/extra" ] || fail "alpha/extra compiled at sha1"
[ -f "$test_out/private-tsconfig-alpha.json" ] || fail "private-tsconfig-alpha.json not generated"
grep -Fq '/alpha/packs/**/*.ts' "$test_out/private-tsconfig-alpha.json" || fail "private-tsconfig-alpha missing packs include"
grep -Fq '/alpha/sets/**/*.ts' "$test_out/private-tsconfig-alpha.json" || fail "private-tsconfig-alpha missing sets include"
grep -Fq '/alpha/lib/**/*.ts' "$test_out/private-tsconfig-alpha.json" || fail "private-tsconfig-alpha missing lib include"
! grep -Fq '/alpha/**/*.ts' "$test_out/private-tsconfig-alpha.json" || fail "private-tsconfig-alpha included whole game dir"

run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" -- check beta --pinned
assert_status 0 "check beta --pinned (no lib/)"
[ -f "$test_out/private-tsconfig-beta.json" ] || fail "private-tsconfig-beta.json not generated"
[ -d "$test_out/private-content/beta/main" ] || fail "beta/main not compiled"
[ ! -e "$test_out/content" ] || fail "private check touched public content_root"

# A type error in a private game must be refused by tsc (before evaluate.mjs strips types).
run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" -- check badtype --pinned
assert_status 1 "check badtype --pinned refuses TS type error"
grep -Fq "TS2322" "$work/stdout" "$work/stderr" \
    || fail "badtype did not report TS2322 (stdout: $(cat "$work/stdout"); stderr: $(cat "$work/stderr"))"
[ ! -d "$test_out/private-content/badtype" ] || fail "badtype should not compile after tsc failure"

# 7. Local clone via MORK_PRIVATE_CONTENT_DIR: validation, warnings, dirty/diverged edits, --pinned, --pinned --fresh.
run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" "MORK_PRIVATE_CONTENT_DIR=$work/no-such-dir" -- check alpha
assert_status 2 "non-existent MORK_PRIVATE_CONTENT_DIR"

mkdir -p "$work/not-a-git-dir"
run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" "MORK_PRIVATE_CONTENT_DIR=$work/not-a-git-dir" -- check alpha
assert_status 2 "non-git MORK_PRIVATE_CONTENT_DIR"

dev_clone=$work/dev-clone
git clone -q "file://$bare_repo" "$dev_clone"
git -C "$dev_clone" config user.name test-author
git -C "$dev_clone" config user.email test-author@localhost
git -C "$dev_clone" config commit.gpgsign false
git -C "$dev_clone" checkout -q "$sha1"

run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" "MORK_PRIVATE_CONTENT_DIR=$dev_clone/alpha" -- check alpha
assert_status 2 "subdirectory MORK_PRIVATE_CONTENT_DIR"

# Clean clone at pin prints one warning and leaves no .source or status marker.
run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" "MORK_PRIVATE_CONTENT_DIR=$dev_clone" -- check alpha
assert_status 0 "check alpha from clean local clone at pin"
assert_stderr_has "MORK_PRIVATE_CONTENT_DIR" "clean clone warning"
assert_stderr_has "clean" "clean clone warning state"
[ "$(grep -c 'MORK_PRIVATE_CONTENT_DIR' "$work/stderr")" -eq 1 ] || fail "expected exactly one local-clone warning"
[ ! -e "$dev_clone/.source" ] && [ ! -e "$dev_clone/status" ] || fail "wrote .source or status in clone"
[ ! -e "$want_cache/.source" ] && [ ! -e "$want_cache/status" ] || fail "wrote .source or status in cache"

# Uncommitted local set is compiled when using local clone; warning marks dirty.
cat > "$dev_clone/alpha/sets/local.content.ts" <<'EOF'
import alphaPack from '../packs/alpha.pack.ts';
import common from './common.ts';

export default { ...alphaPack, ...common };
EOF
run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" "MORK_PRIVATE_CONTENT_DIR=$dev_clone" -- check alpha
assert_status 0 "check alpha from dirty local clone"
assert_stderr_has "dirty" "dirty clone warning"
[ -d "$test_out/private-content/alpha/local" ] || fail "dirty local set not compiled"

# Non-content import in local clone (valid erasable TS so tsc may pass, evaluate.mjs must refuse).
cat > "$dev_clone/alpha/notes/valid_helper.ts" <<'EOF'
export const noteValue = 1;
EOF
cat > "$dev_clone/alpha/sets/bad-note.content.ts" <<'EOF'
import { noteValue } from '../notes/valid_helper.ts';
import alphaPack from '../packs/alpha.pack.ts';
import common from './common.ts';

export default noteValue ? { ...alphaPack, ...common } : { ...alphaPack, ...common };
EOF
run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" "MORK_PRIVATE_CONTENT_DIR=$dev_clone" -- check alpha
assert_status 1 "refuse import from alpha/notes/"
assert_stderr_has "outside" "non-content import refusal message"
rm -f "$dev_clone/alpha/notes/valid_helper.ts" "$dev_clone/alpha/sets/bad-note.content.ts"

# Commit local change without pushing -> warning reports differs from pin.
git -C "$dev_clone" checkout -q -b local-branch
git -C "$dev_clone" add alpha/sets/local.content.ts
git -C "$dev_clone" commit -q -m "unpushed local set"
sha_unpushed=$(git -C "$dev_clone" rev-parse HEAD)

run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" "MORK_PRIVATE_CONTENT_DIR=$dev_clone" -- check alpha
assert_status 0 "check alpha from diverged local clone"
assert_stderr_has "differs from pin" "diverged clone warning"

# --pinned ignores local clone and prunes local-only set.
run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" "MORK_PRIVATE_CONTENT_DIR=$dev_clone" -- check alpha --pinned
assert_status 0 "check alpha --pinned ignores local clone"
assert_stderr_lacks "MORK_PRIVATE_CONTENT_DIR" "--pinned must not warn about local clone"
[ ! -d "$test_out/private-content/alpha/local" ] || fail "--pinned did not prune local-only set"

# check --fresh without --pinned exits 2.
run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" -- check alpha --fresh
assert_status 2 "check --fresh without --pinned"

# --pinned --fresh forces a cold fetch even when cache directory already exists, catching unpushed pin.
unpushed_pin=$work/unpushed.pin
printf '%s\n' "$sha_unpushed" > "$unpushed_pin"
mkdir -p "$test_build/private-content/$sha_unpushed/alpha/sets"
run_task "MORK_PRIVATE_CONTENT_PIN=$unpushed_pin" "MORK_PRIVATE_CONTENT_URL=file://$bare_repo" \
    -- check alpha --pinned --fresh
assert_status 1 "check --pinned --fresh refuses unpushed commit even with stale cache dir"
assert_stderr_has "MORK_PRIVATE_CONTENT_URL" "unpushed error names env var"
assert_stderr_has "$sha_unpushed" "unpushed error names pin"
assert_stderr_has "unpushed commit" "unpushed error kind"
assert_stderr_lacks "$secret_token" "unpushed error redacts URL"
assert_stderr_lacks "fatal:" "unpushed error suppresses git stderr"

# --pinned --fresh succeeds on pushed sha2 and compiles extra.
printf '%s\n' "$sha2" > "$pin_file"
run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" "MORK_PRIVATE_CONTENT_URL=file://$bare_repo" \
    -- check alpha --pinned --fresh
assert_status 0 "check alpha --pinned --fresh on pushed sha2"
[ -d "$test_out/private-content/alpha/extra" ] || fail "sha2 extra set not compiled after --pinned --fresh"

# 8. Error paths redact raw git stderr and URL.
dead_pin=$work/dead.pin
dead_sha=deadbeefdeadbeefdeadbeefdeadbeefdeadbeef
printf '%s\n' "$dead_sha" > "$dead_pin"

run_task "MORK_PRIVATE_CONTENT_PIN=$dead_pin" \
    "MORK_PRIVATE_CONTENT_URL=file://$work/missing-$secret_token.git" -- fetch
assert_status 1 "unreachable repository"
assert_stderr_has "MORK_PRIVATE_CONTENT_URL" "unreachable names env var"
assert_stderr_has "$dead_sha" "unreachable names pin"
assert_stderr_has "unreachable repository" "unreachable kind"
assert_stderr_lacks "$secret_token" "unreachable redacts URL"
assert_stderr_lacks "fatal:" "unreachable suppresses git stderr"

ssh_stub=$work/ssh-denied.sh
printf '%s\n' '#!/usr/bin/env bash' 'echo "Permission denied (publickey)." >&2' 'exit 128' > "$ssh_stub"
chmod +x "$ssh_stub"
run_task "MORK_PRIVATE_CONTENT_PIN=$dead_pin" \
    "MORK_PRIVATE_CONTENT_URL=ssh://$secret_token.invalid/org/repo.git" \
    "GIT_SSH_COMMAND=$ssh_stub" -- fetch
assert_status 1 "access denied"
assert_stderr_has "MORK_PRIVATE_CONTENT_URL" "access denied names env var"
assert_stderr_has "$dead_sha" "access denied names pin"
assert_stderr_has "access denied" "access denied kind"
assert_stderr_lacks "$secret_token" "access denied redacts URL"
assert_stderr_lacks "Permission denied" "access denied suppresses git stderr"
assert_stderr_lacks "fatal:" "access denied suppresses git fatal"

# Absent game / invalid names / absent set.
run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" -- check gamma --pinned
assert_status 1 "absent game"

for bad_name in "../escape" "Alpha" "-bad" "a/b"; do
    run_task "MORK_PRIVATE_CONTENT_PIN=$pin_file" -- check "$bad_name" --pinned
    assert_status 2 "invalid game name $bad_name"
done

# 9. play orchestration: compiles set, reuses up-to-date build, passes --content/--slot/--fresh to harness.
play_out=$work/play-out
play_bin=$work/play-bin
real_cargo=$(command -v cargo)
mkdir -p "$play_out/linux" "$play_out/cargo/release" "$play_out/assets" "$play_bin"
printf '%s\n' '#!/usr/bin/env bash' 'exit 0' > "$play_out/linux/client-window"
printf '%s\n' '#!/usr/bin/env bash' 'exit 0' > "$play_out/cargo/release/mork-server"
chmod +x "$play_out/linux/client-window" "$play_out/cargo/release/mork-server"
echo "name play-stub" > "$play_out/linux/identity"
echo "name play-stub" > "$play_out/cargo/release/identity"
: > "$play_out/assets/.unpacked"

# Keep mork-content compiling against the real warm cargo tree while server_binary reads $play_out/cargo.
cat > "$play_bin/cargo" <<EOF
#!/usr/bin/env bash
set -euo pipefail
CARGO_TARGET_DIR="$cargo_dir" exec "$real_cargo" "\$@"
EOF
chmod +x "$play_bin/cargo"

stub_harness=$work/stub-harness.sh
harness_log=$work/harness.log
cat > "$stub_harness" <<EOF
#!/usr/bin/env bash
set -euo pipefail
case "\${1:-} \${2:-}" in
    "stamp built") echo "name play-stub" ;;
    "stamp unmoved") exit 0 ;;
    "run play") printf '%s\n' "\$*" >> "$harness_log" ;;
    *) echo "unexpected harness call: \$*" >&2; exit 99 ;;
esac
EOF
chmod +x "$stub_harness"

: > "$harness_log"
run_task "PATH=$play_bin:$PATH" "MORK_OUT=$play_out" "CARGO_TARGET_DIR=$play_out/cargo" \
    "MORK_HARNESS=$stub_harness" "MORK_PRIVATE_CONTENT_PIN=$pin_file" \
    -- play alpha base --fresh --pinned
assert_status 0 "play alpha base --fresh --pinned"
[ -d "$play_out/private-content/alpha/base" ] || fail "play did not compile alpha/base"
grep -qxF "run play --content $play_out/private-content/alpha/base --slot alpha_base --fresh" "$harness_log" \
    || fail "play --fresh passed wrong harness args: $(cat "$harness_log")"

: > "$harness_log"
run_task "PATH=$play_bin:$PATH" "MORK_OUT=$play_out" "CARGO_TARGET_DIR=$play_out/cargo" \
    "MORK_HARNESS=$stub_harness" "MORK_PRIVATE_CONTENT_PIN=$pin_file" \
    -- play alpha alt --pinned
assert_status 0 "play alpha alt --pinned"
grep -qxF "run play --content $play_out/private-content/alpha/alt --slot alpha_alt" "$harness_log" \
    || fail "play passed wrong harness args: $(cat "$harness_log")"

# Distinct (game, set) pairs whose hyphenated concatenation collides must map to distinct slots.
: > "$harness_log"
run_task "PATH=$play_bin:$PATH" "MORK_OUT=$play_out" "CARGO_TARGET_DIR=$play_out/cargo" \
    "MORK_HARNESS=$stub_harness" "MORK_PRIVATE_CONTENT_PIN=$pin_file" \
    -- play red-fox base --fresh --pinned
assert_status 0 "play red-fox base --fresh --pinned"
run_task "PATH=$play_bin:$PATH" "MORK_OUT=$play_out" "CARGO_TARGET_DIR=$play_out/cargo" \
    "MORK_HARNESS=$stub_harness" "MORK_PRIVATE_CONTENT_PIN=$pin_file" \
    -- play red fox-base --fresh --pinned
assert_status 0 "play red fox-base --fresh --pinned"
grep -qxF "run play --content $play_out/private-content/red-fox/base --slot red-fox_base --fresh" "$harness_log" \
    || fail "play red-fox base passed wrong slot: $(cat "$harness_log")"
grep -qxF "run play --content $play_out/private-content/red/fox-base --slot red_fox-base --fresh" "$harness_log" \
    || fail "play red fox-base passed wrong slot: $(cat "$harness_log")"

: > "$harness_log"
run_task "PATH=$play_bin:$PATH" "MORK_OUT=$play_out" "CARGO_TARGET_DIR=$play_out/cargo" \
    "MORK_HARNESS=$stub_harness" "MORK_PRIVATE_CONTENT_PIN=$pin_file" \
    -- play alpha no-such-set --pinned
assert_status 1 "play absent set fails before running harness"
[ ! -s "$harness_log" ] || fail "play ran harness for absent set"

# ================================================================================================
# 10. Pre-push leak guard (.githooks/pre-push)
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

# Cache-based lookup (MORK_PRIVATE_CONTENT_DIR unset, cache present from Step 2).
printf '%s\n' "$sha1" > "$guard_dir/cached.pin"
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
