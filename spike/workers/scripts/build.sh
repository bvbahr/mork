#!/bin/sh
# Builds the core, its header and the C binaries: `build.sh [linux|ubsan|asan|tsan]`.
#   linux  zig cc, the plain build the bench uses
#   ubsan  zig cc with UBSan on the C side; the core with overflow checks
#   asan   system gcc with ASan and UBSan, the core compiled with ASan (zig cc cannot link ASan)
#   tsan   system gcc with TSan, the core compiled with TSan
# Binaries: $MORK_BUILD/workers/<variant>/{test,bench,negative}
set -eu
. "$(dirname "$0")/env.sh"
variant=${1:-linux}

case "$variant" in
    linux)
        cc="zig cc -target $linux_target"
        cflags="-O2 -g"
        ldflags="-lpthread -ldl -lm -lunwind"
        (cd "$here" && cargo build --release --features debug-api -p mork-core --target-dir "$out/cargo-linux")
        core_lib=$out/cargo-linux/release/libmork_core.a
        ;;
    ubsan)
        cc="zig cc -target $linux_target"
        cflags="-O1 -g -fsanitize=undefined -fno-sanitize-recover=undefined"
        ldflags="-lpthread -ldl -lm -lunwind"
        (cd "$here" && RUSTFLAGS="-Cdebug-assertions=on -Coverflow-checks=on" \
            cargo build --release --features debug-api -p mork-core --target-dir "$out/cargo-ubsan")
        core_lib=$out/cargo-ubsan/release/libmork_core.a
        ;;
    asan)
        cc="gcc"
        cflags="-O1 -g -fno-omit-frame-pointer -fsanitize=address,undefined -fno-sanitize-recover=undefined"
        ldflags="-lpthread -ldl -lm"
        (cd "$here" && cargo_sanitized address)
        core_lib=$out/cargo-address/$rust_target/release/libmork_core.a
        ;;
    tsan)
        cc="gcc"
        cflags="-O1 -g -fno-omit-frame-pointer -fsanitize=thread"
        ldflags="-lpthread -ldl -lm"
        (cd "$here" && cargo_sanitized thread)
        core_lib=$out/cargo-thread/$rust_target/release/libmork_core.a
        ;;
    *) echo "build: unknown variant '$variant' (linux|ubsan|asan|tsan)" >&2; exit 2 ;;
esac

# The header comes from the Rust source, never from a committed file.
mkdir -p "$include_dir"
(cd "$here" && cbindgen --config core/cbindgen.toml --crate mork-core --output "$include_dir/mork_core.h" 2>&1 \
    | grep -v '^WARN' || true)
[ -s "$include_dir/mork_core.h" ] || { echo "build: header generation failed" >&2; exit 1; }

dir=$out/$variant
mkdir -p "$dir/obj"
sources="platform harness"
for name in $sources test_main bench_main negative_main; do
    # shellcheck disable=SC2086 # cc and flags are words
    $cc -std=c17 -Wall -Wextra -Werror $cflags -DMORK_CORE_DEBUG_API -I"$include_dir" -I"$here/client" \
        -c "$here/client/$name.c" -o "$dir/obj/$name.o"
done
objects() { for name in "$@"; do printf '%s ' "$dir/obj/$name.o"; done; }
for binary in test bench negative; do
    # shellcheck disable=SC2046,SC2086
    $cc $cflags -o "$dir/$binary" $(objects $sources ${binary}_main) "$core_lib" $ldflags
done
echo "built $dir/{test,bench,negative}"
