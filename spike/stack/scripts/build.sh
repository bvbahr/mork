#!/bin/sh
# Builds the core, its header, the server and the clients: `build.sh [linux|asan|windows]`.
#   linux    zig cc, glibc floor from env.sh
#   asan     system gcc with ASan+UBSan, headless client only: zig cc ships UBSan but cannot
#            link the ASan runtime
#   windows  zig cc, x86_64-windows-gnu; Rust's GNU target, zig as its linker
# Client outputs: `client` (headless) and, except under asan, `client-window` (sokol).
set -eu
. "$(dirname "$0")/env.sh"
variant=${1:-linux}

headless_sources="platform flow headless_main"
window_sources="platform flow window_main shot png"
# zig cc supports clang's -MJ (compile_commands fragments); gcc does not.
emit_cdb=yes
build_window=yes
sokol=/scratch/agent2/mork/deps/sokol

case "$variant" in
    linux)
        target_dir=$cargo_dir/release
        cargo_target=""
        cc="zig cc -target $linux_target"
        cflags="-O2 -g"
        # Rust's std wants the unwinder (libgcc_s elsewhere); zig bundles libunwind.
        ldflags="-lpthread -ldl -lm -lunwind"
        # sokol_app's X11 and GL headers are the system's; zig's own libc headers stay first.
        window_cflags="-idirafter /usr/include -DSOKOL_GLCORE"
        window_ldflags="-L/usr/lib/x86_64-linux-gnu -lX11 -lXi -lXcursor -lGL"
        exe_suffix=""
        ;;
    asan)
        target_dir=$cargo_dir/release
        cargo_target=""
        cc="gcc"
        emit_cdb=no
        build_window=no
        cflags="-O1 -g -fno-omit-frame-pointer -fsanitize=address,undefined -fno-sanitize-recover=undefined"
        ldflags="-lpthread -ldl -lm"
        exe_suffix=""
        ;;
    windows)
        target_dir=$cargo_dir/x86_64-pc-windows-gnu/release
        cargo_target="--target x86_64-pc-windows-gnu"
        cc="zig cc -target $windows_target"
        cflags="-O2 -g"
        # What Rust's std and the sockets need from Windows, from `rustc --print native-static-libs`.
        ldflags="-lws2_32 -luserenv -lbcrypt -lntdll -lunwind"
        # Console subsystem with main(): the spike's window prints to a terminal too.
        window_cflags="-DSOKOL_D3D11 -DSOKOL_WIN32_FORCE_MAIN"
        window_ldflags="-lgdi32 -lole32 -luser32 -lshell32 -ld3d11 -ldxgi"
        exe_suffix=.exe
        ;;
    *) echo "build: unknown variant '$variant' (linux|asan|windows)" >&2; exit 2 ;;
esac

# The header comes from the Rust source, never from a committed file.
mkdir -p "$include_dir"
(cd "$here" && cbindgen --config core/cbindgen.toml --crate mork-core \
    --output "$include_dir/mork_core.h" 2>&1 | grep -v '^WARN' || true)
[ -s "$include_dir/mork_core.h" ] || { echo "build: header generation failed" >&2; exit 1; }

# The linker wrapper and the C compiler cargo's build scripts use for ring's C and assembly.
# shellcheck disable=SC2086 # cargo_target is a flag pair or empty
(cd "$here" && \
    CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$here/scripts/zig-cc-linux.sh" \
    CC_x86_64_unknown_linux_gnu="$here/scripts/zig-cc-linux.sh" \
    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$here/scripts/zig-cc-windows.sh" \
    CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-C dlltool=$here/scripts/zig-dlltool.sh" \
    CC_x86_64_pc_windows_gnu="$here/scripts/zig-cc-windows.sh" \
    AR_x86_64_pc_windows_gnu="$here/scripts/zig-ar.sh" \
    cargo build --release $cargo_target -p mork-core -p mork-server)

dir=$(variant_dir "$variant")
mkdir -p "$dir/obj" "$dir/cdb"

# compile <source> <object name> <flags...>
compile() {
    src=$1 name=$2
    shift 2
    fragment=""
    [ "$emit_cdb" = yes ] && fragment="-MJ $dir/cdb/$name.json"
    # shellcheck disable=SC2086
    $cc -std=c17 -Wall -Wextra -Werror $cflags $fragment "$@" -I"$include_dir" -I"$here/client" \
        -c "$src" -o "$dir/obj/$name.o"
}

# objects <names...>: prints the object paths.
objects() { for name in "$@"; do printf '%s ' "$dir/obj/$name.o"; done; }

for name in $headless_sources; do compile "$here/client/$name.c" "$name"; done
# shellcheck disable=SC2046,SC2086
$cc $cflags -o "$dir/client$exe_suffix" $(objects $headless_sources) "$target_dir/libmork_core.a" $ldflags
built="$dir/client$exe_suffix"

if [ "$build_window" = yes ]; then
    # sokol is third-party: its own relaxed flags, compiled once, never with -Werror.
    # shellcheck disable=SC2086
    $cc -std=gnu17 -w $cflags $window_cflags -I"$sokol" -I"$sokol/util" -c "$here/client/vendor/sokol_impl.c" \
        -o "$dir/obj/sokol_impl.o"
    for name in $window_sources; do
        # shellcheck disable=SC2086
        compile "$here/client/$name.c" "$name" -I"$sokol" -I"$sokol/util" $window_cflags
    done
    # shellcheck disable=SC2046,SC2086
    $cc $cflags -o "$dir/client-window$exe_suffix" $(objects $window_sources) "$dir/obj/sokol_impl.o" \
        "$target_dir/libmork_core.a" $ldflags $window_ldflags
    built="$built and $dir/client-window$exe_suffix"
fi

# Each -MJ fragment is one object with a trailing comma; join them into a valid database.
if [ "$emit_cdb" = yes ]; then
    for fragment in "$dir"/cdb/*.json; do
        jq -Rs 'sub(",\\s*$"; "") | fromjson' "$fragment"
    done | jq -s . > "$dir/compile_commands.json"
fi

echo "built $built and $target_dir/mork-server$exe_suffix"
