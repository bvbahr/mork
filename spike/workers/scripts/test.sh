#!/bin/sh
# Builds and runs the checks plain and under UBSan, ASan and TSan: `test.sh [variant...]`.
# A sanitizer run must be clean, and its negative control, a deliberate fault of the kind it
# guards against, must be reported: otherwise a clean run would prove nothing.
set -eu
. "$(dirname "$0")/env.sh"
variants=${*:-linux ubsan asan tsan}

# The core's own unit tests: payload sizes and determinism.
(cd "$here" && cargo test --features debug-api --target-dir "$out/cargo-test" -q)

# negative <variant> <binary> <argument> <report text the sanitizer must print>
negative() {
    log=$out/$1/negative-$3.log
    if "$out/$1/$2" "$3" > "$log" 2>&1; then
        echo "FAIL: $1 negative control '$3' was not stopped" >&2
        exit 1
    fi
    grep -q "$4" "$log" || { echo "FAIL: $1 negative control '$3' did not report '$4'" >&2; exit 1; }
    echo "$1: negative control '$3' reported '$4', as it must"
}

for variant in $variants; do
    "$(dirname "$0")/build.sh" "$variant"
    echo "== $variant"
    export UBSAN_OPTIONS=halt_on_error=1:print_stacktrace=1
    export TSAN_OPTIONS=halt_on_error=1:second_deadlock_stack=1
    case "$variant" in
        linux|ubsan) rounds=400 ;;
        asan) rounds=150 ;;
        tsan) rounds=60 ;;
    esac
    "$out/$variant/test" "$rounds"
    # A Closed reported before the workers are done must be noticed by every build; under TSan
    # the race it is may be what reports first.
    negative "$variant" negative early-close "after reporting it closed\|ThreadSanitizer: data race"
    case "$variant" in
        asan) negative "$variant" negative overrun "AddressSanitizer: use-after-poison\|AddressSanitizer: heap-buffer-overflow" ;;
        tsan) negative "$variant" negative race "ThreadSanitizer: data race" ;;
    esac
done
echo "OK: $variants"
