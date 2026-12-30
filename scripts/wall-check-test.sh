#!/usr/bin/env bash
# Proves that wall-check.sh fails on a wall-clock read planted in test code, unmarked, wherever test
# code is and however it reads: an `elapsed()` bound in a test file, a timeout of any kind, a
# difference of instants or of `clock::now_ns`, the server's lateness compared or its overruns
# counted in a source file's test module, a read in support, in a module a test declares, on a line
# that begins with code that looks like a comment or after a comment closed on it; a marker that is
# not one (Rust's `report`, C's `measure`, a marker line with more on it); a window read once more than it is
# listed, and a listed window no test has any more. And that it passes a marked read, a read under a
# marker line, a listed window, a read named in a comment or a string, and production code, before
# a test module or after one declared in a file of its own, and whatever the top-level `.work/` holds.
# That a `Wall` cannot be compared at all
# is test-support's `compile_fail` doctests (test-support/src/wall.rs), which the doc tests run.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
check=$here/scripts/wall-check.sh
work=$run_dir/wall-check-test
failed=0
fail() { echo "wall-check-test: $*" >&2; failed=1; }

# plant <case> <path> <line>...: writes the lines as <path> in the case's git work tree, made fresh
# by its first plant.
plant() {
    local at=$work/$1 path=$2
    shift 2
    [ -d "$at/.git" ] || { mkdir -p "$at/.config" && git -C "$at" init --quiet; }
    mkdir -p "$(dirname "$at/$path")"
    printf '%s\n' "$@" > "$at/$path"
}

# expect <case> <pass|fail> [<what the output holds>...]: runs the check on the case's tree.
expect() {
    local at=$work/$1 outcome=$2 said status=0 holds
    shift 2
    git -C "$at" add --all
    said=$("$check" "$at" 2>&1) || status=$?
    case $outcome in
        pass) [ "$status" = 0 ] || fail "$(basename "$at"): the check failed: $said" ;;
        fail) [ "$status" != 0 ] || fail "$(basename "$at"): the check passed" ;;
    esac
    for holds in "$@"; do
        [[ $said == *"$holds"* ]] || fail "$(basename "$at"): the check did not say '$holds': $said"
    done
}

# not_said <case> <text>: the check's output on the case's tree does not hold <text>.
not_said() {
    [[ $("$check" "$work/$1" 2>&1) != *"$2"* ]] || fail "$1: the check said '$2'"
}

rm -rf "$work"
unmarked="reads the wall clock in a test, unmarked"

plant elapsed-bound server/tests/quick.rs '#[test]' 'fn quick() {' '    let t = Instant::now();' \
    '    assert!(t.elapsed() < Duration::from_secs(5));' '}'
expect elapsed-bound fail "server/tests/quick.rs:3 $unmarked" "server/tests/quick.rs:4 $unmarked"

plant timeouts core/tests/waits.rs 'fn waits() {' '    let _ = channel.recv_timeout(LIMIT);' \
    '    let _ = condvar.wait_timeout(guard, LIMIT);' '    std::thread::park_timeout(LIMIT);' \
    '    let took = later.duration_since(earlier);' '    assert!(clock::now_ns() - started_ns < LIMIT_NS);' '}'
expect timeouts fail "core/tests/waits.rs:2 $unmarked" "core/tests/waits.rs:3 $unmarked" \
    "core/tests/waits.rs:4 $unmarked" "core/tests/waits.rs:5 $unmarked" "core/tests/waits.rs:6 $unmarked"

plant a-test-module server/src/sim.rs \
    'fn lateness(stats: &Stats) -> Duration {' '    let x = 1;' '    stats.lateness.percentile(0.5)' '}' \
    '#[cfg(test)]' 'mod tests {' '    fn on_time(stats: Stats) { assert!(stats.lateness.percentile(0.5) < PERIOD); }' \
    '    fn overran(stats: Stats) { assert_eq!(stats.load_overruns + stats.missed_ticks, 0); }' '}' \
    'fn after() -> Instant { Instant::now() }'
expect a-test-module fail "server/src/sim.rs:7 $unmarked" "server/src/sim.rs:8 $unmarked"
not_said a-test-module "sim.rs:3 "
not_said a-test-module "sim.rs:10 "

plant support server/tests/support/mod.rs 'pub fn took_ms(started: Instant) -> u128 { started.elapsed().as_millis() }'
expect support fail "server/tests/support/mod.rs:1 $unmarked"

plant like-a-comment server/tests/tally.rs 'fn tally(worst: &mut Duration, started: Instant) {' \
    '    *worst = (*worst).max(started.elapsed());' '    /* x */ assert!(started.elapsed() < LIMIT);' \
    '    let u = "http://x"; assert!(started.elapsed() < LIMIT);' \
    '    /* // */ assert!(started.elapsed() < LIMIT);' \
    '    /*' '    // */ assert!(started.elapsed() < LIMIT);' '}'
expect like-a-comment fail "server/tests/tally.rs:2 $unmarked" "server/tests/tally.rs:3 $unmarked" \
    "server/tests/tally.rs:4 $unmarked" "server/tests/tally.rs:5 $unmarked" "server/tests/tally.rs:7 $unmarked"

plant not-markers server/tests/marks.rs 'fn marks() {' '    let took = started.elapsed(); // wall: report' \
    '    // wall: guard plus anything' '    assert!(started.elapsed() < LIMIT);' \
    '    std::thread::sleep(FRAME); // wall: pace, and more' '}'
plant not-markers client/src/ui_test_main.c 'uint64_t start = now_ms(); /* wall: measure */'
expect not-markers fail "server/tests/marks.rs:2 $unmarked" "server/tests/marks.rs:4 $unmarked" \
    "server/tests/marks.rs:5 $unmarked" "client/src/ui_test_main.c:1 $unmarked"

plant declared-modules core/src/lib.rs '#[cfg(test)] mod checks;' '#[cfg(test)]' 'pub(crate) mod helpers;' \
    'pub fn now() -> Instant { Instant::now() }' '#[cfg(test)]' '#[path = "elsewhere/placed.rs"]' 'mod placed;' \
    'pub fn after_placed() -> Instant { Instant::now() }'
plant declared-modules core/src/checks.rs 'fn checks() { assert!(started.elapsed() < LIMIT); }'
plant declared-modules core/src/helpers.rs 'pub fn wait() { std::thread::sleep(WINDOW); }'
plant declared-modules core/src/elsewhere/placed.rs 'fn placed() { let _ = SystemTime::now(); }'
expect declared-modules fail "core/src/checks.rs:1 $unmarked" "core/src/helpers.rs:1 $unmarked" \
    "core/src/elsewhere/placed.rs:1 $unmarked"
not_said declared-modules "lib.rs:4 "
not_said declared-modules "lib.rs:8 "

plant under-a-test-module core/src/walk.rs '#[cfg(test)]' 'mod tests;'
plant under-a-test-module core/src/walk/tests.rs 'mod faceted;'
plant under-a-test-module core/src/walk/tests/faceted.rs 'mod shapes;'
plant under-a-test-module core/src/walk/tests/faceted/shapes.rs 'fn wait() { std::thread::sleep(WINDOW); }'
expect under-a-test-module fail "core/src/walk/tests/faceted/shapes.rs:1 $unmarked"
not_said under-a-test-module "cannot find"

plant a-module-not-found core/src/lib.rs '#[cfg(test)]' 'mod gone;'
expect a-module-not-found fail "core/src/lib.rs:2 declares a test module the wall check cannot find"

plant once-more server/tests/twice.rs 'fn twice() {' '    std::thread::sleep(WINDOW);' '    std::thread::sleep(WINDOW);' '}'
plant once-more .config/wall-windows.txt 'server/tests/twice.rs: std::thread::sleep(WINDOW);'
expect once-more fail "server/tests/twice.rs:3 $unmarked"
not_said once-more "twice.rs:2 "

plant a-stale-window server/tests/none.rs 'fn none() {}'
plant a-stale-window .config/wall-windows.txt '# a window' 'server/tests/none.rs: std::thread::sleep(WINDOW);'
expect a-stale-window fail "lists a window no test has any more: server/tests/none.rs: std::thread::sleep(WINDOW);"

plant passes server/tests/waits.rs 'fn waits() {' '    std::thread::sleep(FRAME); // wall: pace' '    // wall: guard' \
    '    let closed = timeout(HANG_GUARD, peer.closed());' '    std::thread::sleep(WINDOW);' \
    '    std::thread::sleep(WINDOW);' '    /* Instant::now() in a block comment is not read,' \
    '       nor on a plain line: Instant::now()' \
    '       nor here: Instant::now() */ let said = "nor Instant::now() in a string";' \
    '    let multi = "a multi-line string' \
    '       Instant::now()' \
    '    ";' \
    '    let x = 1; // Instant::now()' \
    "    let quote = '\"'; let path = r#\"a \"raw\" .elapsed() string\"#;" \
    '    let window = Instant::now(); // wall: measure' '}'
plant passes .config/wall-windows.txt 'server/tests/waits.rs: std::thread::sleep(WINDOW);' \
    'server/tests/waits.rs: std::thread::sleep(WINDOW);'
plant passes client/src/ui_test_main.c 'uint64_t start = now_ms(); /* wall: report */' \
    'sleep_ms(FRAME_MS); /* wall: pace */' 'const char *quote = "\"now_ms()\"";'
plant passes core/src/clock.rs 'fn now() -> Instant { Instant::now() }' '#[cfg(test)]' 'mod tests;' \
    'fn later() -> Instant { Instant::now() }'
plant passes core/src/clock/tests.rs '// Instant::now() in a comment is not read.' \
    'fn anchors() -> Instant { Instant::now() } // wall: synthetic'
expect passes pass

# The top-level .work holds records and what units keep beside them, which no build reads; a folder of
# that name further down is code like any other.
plant records .work/task/x/probe/tests/probe.rs 'fn probe() { std::thread::sleep(LONG); }'
plant records .work/task/x/probe/src/lib.rs '#[cfg(test)]' 'mod gone;'
expect records pass
plant records server/.work/tests/quick.rs 'fn quick() { std::thread::sleep(LONG); }'
expect records fail "server/.work/tests/quick.rs:1 $unmarked"
not_said records "probe"

[ "$failed" = 0 ] && echo "wall-check-test: every planted read fails, and every marked read passes"
exit "$failed"
