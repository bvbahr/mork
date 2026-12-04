#!/bin/sh
# Builds the core, its header, the server and the client: `build.sh [linux|asan|windows]`.
#   linux    zig cc, glibc floor from env.sh
#   asan     system gcc with ASan+UBSan: zig cc ships UBSan but cannot link the ASan runtime
#   windows  zig cc, x86_64-windows-gnu; Rust's GNU target, zig as its linker
set -eu
. "$(dirname "$0")/env.sh"
variant=${1:-linux}

# The header comes from the Rust source, never from a committed file.
generate_header() {
    mkdir -p "$include_dir"
    (cd "$here" && cbindgen --config core/cbindgen.toml --crate mork-core \
        --output "$include_dir/mork_core.h" 2>&1 | grep -v '^WARN' || true)
    [ -s "$include_dir/mork_core.h" ] || { echo "build: header generation failed" >&2; exit 1; }
}

client_sources="block main"
# zig cc supports clang's -MJ (compile_commands fragments); gcc does not.
emit_cdb=yes

case "$variant" in
    linux)
        target_dir=$cargo_dir/release
        cargo_target=""
        cc="zig cc -target $linux_target"
        cflags="-O2 -g"
        # Rust's std wants the unwinder (libgcc_s elsewhere); zig bundles libunwind.
        ldflags="-lpthread -ldl -lm -lunwind"
        exe=client
        ;;
    asan)
        target_dir=$cargo_dir/release
        cargo_target=""
        cc="gcc"
        emit_cdb=no
        cflags="-O1 -g -fno-omit-frame-pointer -fsanitize=address,undefined -fno-sanitize-recover=undefined"
        ldflags="-lpthread -ldl -lm"
        exe=client
        ;;
    windows)
        target_dir=$cargo_dir/x86_64-pc-windows-gnu/release
        cargo_target="--target x86_64-pc-windows-gnu"
        cc="zig cc -target $windows_target"
        cflags="-O2 -g"
        # What Rust's std needs from Windows, from `rustc --print native-static-libs`.
        ldflags="-lws2_32 -luserenv -lbcrypt -lntdll -lunwind"
        exe=client.exe
        ;;
    *) echo "build: unknown variant '$variant' (linux|asan|windows)" >&2; exit 2 ;;
esac

generate_header

# shellcheck disable=SC2086 # cargo_target is a flag pair or empty
(cd "$here" && CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$here/scripts/zig-cc-windows.sh" \
    cargo build --release $cargo_target -p mork-core -p mork-server)

dir=$(variant_dir "$variant")
mkdir -p "$dir/obj" "$dir/cdb"
for name in $client_sources; do
    fragment=""
    [ "$emit_cdb" = yes ] && fragment="-MJ $dir/cdb/$name.json"
    # shellcheck disable=SC2086
    $cc -std=c17 -Wall -Wextra -Werror $cflags $fragment -I"$include_dir" -I"$here/client" \
        -c "$here/client/$name.c" -o "$dir/obj/$name.o"
done
# shellcheck disable=SC2086
$cc $cflags -o "$dir/$exe" "$dir"/obj/*.o "$target_dir/libmork_core.a" $ldflags

# Each -MJ fragment is one object with a trailing comma; join them into a valid database.
if [ "$emit_cdb" = yes ]; then
    for name in $client_sources; do
        jq -Rs 'sub(",\\s*$"; "") | fromjson' "$dir/cdb/$name.json"
    done | jq -s . > "$dir/compile_commands.json"
fi

server=mork-server
[ "$variant" = windows ] && server=mork-server.exe
echo "built $dir/$exe and $target_dir/$server"
