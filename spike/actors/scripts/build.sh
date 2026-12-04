#!/bin/sh
# Builds the core and the bench, the core's C header, the client and the C test of the API, all
# optimised. sokol is compiled once with third-party flags; the spike's own C always rebuilds,
# warnings as errors, and zig's cache skips what has not changed.
set -eu
. "$(dirname "$0")/env.sh"
for header in "$sokol/sokol_gfx.h" "$egl_headers/EGL/egl.h"; do
    [ -s "$header" ] || { echo "build: no $header; run \`mise run setup\`" >&2; exit 1; }
done
cd "$here"
cargo build --quiet --release --workspace
core_lib=$CARGO_TARGET_DIR/release/libactors_core.a

# The header comes from the Rust source, never from a committed file.
mkdir -p "$include_dir" "$client_dir/obj"
cbindgen --quiet --config core/cbindgen.toml --crate actors-core --output "$include_dir/actors_core.h"

cc="zig cc -target $linux_target"
opt="-O2 -g"
# sokol_app's X11 and GL headers are the system's; zig's own libc headers stay first.
system="-idirafter $(pkg-config --variable=includedir gl) -DSOKOL_GLCORE -DSOKOL_NO_ENTRY"
# Khronos' EGL headers, for the headless client, which loads libEGL at run time.
includes="-I$sokol -I$include_dir -I$egl_headers"
# sokol_app needs POSIX declarations such as clock_gettime, which strict C17 hides.
vendor_c="-std=gnu17 -w $opt $includes $system"
own_c="-std=gnu17 -Wall -Wextra -Werror $opt $includes $system"

pids=""
compile() {
    flags=$1 src=$2 obj=$3
    $cc $flags -c "$src" -o "$obj" &
    pids="$pids $!"
}
[ "$client_dir/obj/sokol_impl.o" -nt "$here/client/vendor/sokol_impl.c" ] ||
    compile "$vendor_c" "$here/client/vendor/sokol_impl.c" "$client_dir/obj/sokol_impl.o"
client_sources="main surface egl crowd director render probe gpu_timer gpu_counts stats shot png"
for name in $client_sources api_test; do
    compile "$own_c" "$here/client/$name.c" "$client_dir/obj/$name.o"
done
for pid in $pids; do wait "$pid"; done

# Rust's std wants the unwinder; zig bundles libunwind.
rust_libs="-lpthread -ldl -lm -lunwind"
client_objs=$(for name in $client_sources sokol_impl; do printf '%s ' "$client_dir/obj/$name.o"; done)
# shellcheck disable=SC2086 # word lists
$cc $opt -o "$client_dir/actors-client" $client_objs "$core_lib" \
    -L"$(pkg-config --variable=libdir gl)" -lX11 -lXi -lXcursor -lGL $rust_libs &
link_client=$!
$cc $opt -o "$client_dir/api_test" "$client_dir/obj/api_test.o" "$core_lib" $rust_libs
wait "$link_client"
