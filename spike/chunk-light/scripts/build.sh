#!/bin/sh
# Builds the bench for both chunk edges, and the client on the core's 16 edge: the core's header
# (made from its source, never committed), its staticlib, then the C client through zig cc.
set -eu
. "$(dirname "$0")/env.sh"
cd "$here"
[ -f "$sokol/sokol_gfx.h" ] || { echo "build: no sokol; run 'mise run setup'" >&2; exit 1; }
[ -f "$egl_include/EGL/egl.h" ] || { echo "build: no EGL headers; run 'mise run setup'" >&2; exit 1; }

# Both bench builds write the binary to the same path, so each is copied out under its edge's name.
cargo build --release -p chunk-light-bench --features edge32
cp "$target_dir/release/chunk-light-bench" "$target_dir/release/chunk-light-bench-32"
# The 16 build last, so the core's staticlib left in the target dir is the one the client links.
cargo build --release -p chunk-light-bench -p chunk-light-core
cp "$target_dir/release/chunk-light-bench" "$target_dir/release/chunk-light-bench-16"

mkdir -p "$client_dir/include" "$client_dir/obj"
cbindgen --quiet --config core/cbindgen.toml --crate chunk-light-core --output "$client_dir/include/chunk_light.h"

cc="zig cc -target $linux_target"
cflags="-O2 -g"
# sokol_app's X11 and GL headers are the system's; zig's own libc headers stay first.
system_cflags="-idirafter /usr/include -DSOKOL_GLCORE -I$sokol -I$egl_include"
# Rust's std wants the unwinder; zig bundles libunwind.
ldflags="-L/usr/lib/x86_64-linux-gnu -lX11 -lXi -lXcursor -lGL -lpthread -ldl -lm -lunwind"

# sokol is third-party: its own relaxed flags, never -Werror.
# shellcheck disable=SC2086
$cc -std=gnu17 -w $cflags $system_cflags -c client/vendor/sokol_impl.c -o "$client_dir/obj/sokol_impl.o"
objects="$client_dir/obj/sokol_impl.o"
for name in main surface egl gpu stream scene check report mat4 png shot; do
    # C23 for the header's fixed-type enums and the shader's #embed; POSIX for clocks and hostname.
    # shellcheck disable=SC2086
    $cc -std=c23 -D_POSIX_C_SOURCE=200809L -Wall -Wextra -Werror $cflags $system_cflags -I"$client_dir/include" -Iclient \
        -c "client/$name.c" -o "$client_dir/obj/$name.o"
    objects="$objects $client_dir/obj/$name.o"
done
# shellcheck disable=SC2086
$cc $cflags -o "$client" $objects "$target_dir/release/libchunk_light_core.a" $ldflags
echo "built $client"
