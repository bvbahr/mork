#!/usr/bin/env bash
# Proves that wall-check.sh fails on a wall-clock bound planted in test code: an `elapsed()` bound
# in a test file, a comparison of the server's lateness in a source file's test module, a test
# module in a file of its own under another name, and an allowlisted window no test has any more;
# and that it passes a marked read, a read under a marker line, a listed window, a read in support,
# and a read in a source file before its tests. That a `Wall` cannot be compared at all is
# test-support's `compile_fail` doctests (test-support/src/wall.rs), which the doc tests run.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
check=$here/scripts/wall-check.sh
work=$run_dir/wall-check-test
failed=0
fail() { echo "wall-check-test: $*" >&2; failed=1; }

# tree <case>: a fresh git work tree for the case, empty but for the allowlist's folder.
tree() {
    local at=$work/$1
    rm -rf "$at"
    mkdir -p "$at/.config"
    git -C "$at" init --quiet
    printf '%s\n' "$at"
}

# expect <case> <pass|fail> <what the output holds, or empty>: runs the check on the case's tree.
expect() {
    local at=$work/$1 said status=0
    git -C "$at" add --all
    said=$("$check" "$at" 2>&1) || status=$?
    case $2 in
        pass) [ "$status" = 0 ] || fail "$1: the check failed: $said" ;;
        fail) [ "$status" != 0 ] || fail "$1: the check passed" ;;
    esac
    [ -z "$3" ] || [[ $said == *"$3"* ]] || fail "$1: the check did not say '$3': $said"
}

at=$(tree elapsed-bound)
mkdir -p "$at/server/tests"
printf '%s\n' '#[test]' 'fn quick() {' '    let t = Instant::now();' '    assert!(t.elapsed() < Duration::from_secs(5));' '}' \
    > "$at/server/tests/quick.rs"
expect elapsed-bound fail "server/tests/quick.rs:4 reads the wall clock in a test, unmarked"

at=$(tree lateness-in-a-test-module)
mkdir -p "$at/server/src"
printf '%s\n' 'fn lateness(stats: &Stats) -> Duration { stats.lateness.percentile(0.5) }' '#[cfg(test)]' 'mod tests {' \
    '    fn on_time(stats: Stats) { assert!(stats.lateness.percentile(0.5) < PERIOD); }' '}' > "$at/server/src/sim.rs"
expect lateness-in-a-test-module fail "server/src/sim.rs:4 reads the wall clock in a test, unmarked"
# and only there: the code before the tests is not test code.
[[ $("$check" "$at" 2>&1) != *"sim.rs:1 "* ]] || fail "lateness-in-a-test-module: the code before the tests was read"

at=$(tree a-test-module-elsewhere)
mkdir -p "$at/core/src"
printf '%s\n' '#[cfg(test)]' 'mod checks;' > "$at/core/src/lib.rs"
expect a-test-module-elsewhere fail "core/src/lib.rs:2 declares a test module the wall check cannot find"

at=$(tree a-stale-window)
mkdir -p "$at/server/tests"
printf '%s\n' 'fn none() {}' > "$at/server/tests/none.rs"
printf '%s\n' '# a window' 'server/tests/none.rs: std::thread::sleep(WINDOW);' > "$at/.config/wall-windows.txt"
expect a-stale-window fail "lists a window no test has any more: server/tests/none.rs: std::thread::sleep(WINDOW);"

at=$(tree marked-listed-and-support)
mkdir -p "$at/server/tests/support" "$at/client/src" "$at/core/src"
printf '%s\n' 'fn waits() {' '    std::thread::sleep(FRAME); // wall: pace' '    // wall: guard' \
    '    let closed = timeout(HANG_GUARD, peer.closed());' '    std::thread::sleep(WINDOW);' '}' > "$at/server/tests/waits.rs"
printf '%s\n' 'server/tests/waits.rs: std::thread::sleep(WINDOW);' > "$at/.config/wall-windows.txt"
printf '%s\n' 'pub fn join() -> Wall { let started = Instant::now(); started.elapsed() }' > "$at/server/tests/support/mod.rs"
printf '%s\n' 'uint64_t start = now_ms(); /* wall: report */' 'sleep_ms(FRAME_MS); /* wall: pace */' > "$at/client/src/ui_test_main.c"
printf '%s\n' 'fn now() -> Instant { Instant::now() }' '#[cfg(test)]' 'mod tests;' > "$at/core/src/clock.rs"
printf '%s\n' '// Instant::now() in a comment is not read.' > "$at/core/src/tests.rs"
expect marked-listed-and-support pass ""

[ "$failed" = 0 ] && echo "wall-check-test: every planted bound fails, and every marked read passes"
exit "$failed"
