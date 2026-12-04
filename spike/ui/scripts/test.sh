#!/bin/sh
# Builds, then runs the whole spike suite under one virtual X server and times it: the
# adversarial scripts one per core, then the bench and the checks that take wall time, side by side.
# `test.sh <out dir> [variant]`
set -eu
. "$(dirname "$0")/env.sh"
if [ -z "${SHOT_DISPLAY:-}" ]; then
    "$here/scripts/build.sh" "${2:-normal}"
    exec "$here/scripts/xvfb.sh" "$0" "$@"
fi
started=$(date +%s.%N)
out=$1 variant=${2:-normal}
mkdir -p "$out"
status=0
# The core's rules first: rog1's shared cases among them.
if cargo test --release --manifest-path "$here/core/Cargo.toml" --target-dir "${CARGO_TARGET_DIR:-$build_root/cargo}" \
    > "$out/core.txt" 2>&1; then
    echo "core: $(grep -o '[0-9]* passed' "$out/core.txt" | cut -d' ' -f1 | paste -sd+ | bc) tests ok"
else
    echo "core: FAILED, see $out/core.txt"
    status=1
fi
"$here/scripts/adversarial.sh" "$out/adversarial" "$variant" | grep -v ': client ok:' || true
[ -n "$(grep -v ': client ok:' "$out/adversarial/adversarial.txt")" ] && status=1
echo "adversarial: $(grep -c ': client ok:' "$out/adversarial/adversarial.txt") scripts ok"

"$here/scripts/shot.sh" "$variant" "$out/bench.png" --script "$here/scripts/bench.janet" --frames 600 \
    > "$out/bench.log" 2>&1 &
bench=$!
pids=""
for check in reload abandon pause; do
    "$here/scripts/$check.sh" "$out" "$variant" > "$out/$check.txt" 2>&1 &
    pids="$pids $!"
done
if wait "$bench" && ! grep -q '^ui script:' "$out/bench.log"; then echo "bench: ok"; else echo "bench: FAILED"; status=1; fi
for pid in $pids; do wait "$pid" || status=1; done
cat "$out/reload.txt" "$out/abandon.txt" "$out/pause.txt"
echo "suite: $(echo "$(date +%s.%N) - $started" | bc | cut -d. -f1) s wall"
exit $status
