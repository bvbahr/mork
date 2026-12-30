#!/usr/bin/env bash
# Proves private-content fetching, caching, local-clone workflows, merged typechecking,
# compilation, error redaction and play wiring on isolated scratch file:// repositories. The push guard
# that reads the same content has its own, pre-push-test.sh.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$here/scripts/asserts.sh"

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

exit "$failed"
