#!/bin/sh
# Shows the panic hook: builds the core with the debug API into its own build dir and has
# the client trigger a panic. Succeeds only if the client died by abort (SIGABRT, 134).
set -eu
. "$(dirname "$0")/env.sh"

dir=$out/panic-demo
include=$dir/include
mkdir -p "$include" "$dir/obj"

(cd "$here" && cbindgen --config core/cbindgen.toml --crate mork-core \
    --output "$include/mork_core.h" 2>&1 | grep -v '^WARN' || true)
(cd "$here" && CARGO_TARGET_DIR=$dir/cargo cargo build --release -p mork-core --features debug-api)

sources="platform flow headless_main"
objects=""
for name in $sources; do
    zig cc -target "$linux_target" -std=c17 -Wall -Wextra -Werror -O0 -g -DMORK_CORE_DEBUG_API \
        -I"$include" -I"$here/client" -c "$here/client/$name.c" -o "$dir/obj/$name.o"
    objects="$objects $dir/obj/$name.o"
done
# shellcheck disable=SC2086
zig cc -target "$linux_target" -o "$dir/client" $objects "$dir/cargo/release/libmork_core.a" \
    -lpthread -ldl -lm -lunwind

status=0
"$dir/client" --panic || status=$?
echo "client exit status: $status"
[ "$status" -eq 134 ] || { echo "FAIL: expected abort (134)" >&2; exit 1; }
