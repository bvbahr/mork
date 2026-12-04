#!/bin/sh
# Builds the spike client: `build.sh [normal|asan|tsan]`. Third-party objects are built once per
# variant with relaxed flags; the spike's own files always rebuild, warnings as errors.
set -eu
variant=${1:-normal}
. "$(dirname "$0")/env.sh"
[ -s "$deps/janet-amalg/janet.c" ] && [ -f "$egl_include/EGL/egl.h" ] \
    || { echo "build: no dependencies in $deps; run \`mise run setup\`" >&2; exit 1; }
out=$spike_out/$variant
mkdir -p "$out/obj"

case "$variant" in
    normal) opt="-O2 -g" sanitize_own="" sanitize_vendor="" ;;
    # UBSan stays off third-party code, as sokol-zig does for sokol: its findings there are not ours.
    asan) opt="-O1 -g -fno-omit-frame-pointer"
          sanitize_own="-fsanitize=address,undefined -fno-sanitize-recover=undefined"
          sanitize_vendor="-fsanitize=address" ;;
    # Every object, third-party included, so races through Janet and ImGui are seen too.
    tsan) opt="-O1 -g -fno-omit-frame-pointer"
          sanitize_own="-fsanitize=thread"
          sanitize_vendor="-fsanitize=thread" ;;
    *) echo "unknown variant: $variant (normal|asan|tsan)" >&2; exit 2 ;;
esac

includes="-I$deps/sokol -I$deps/sokol/util -I$deps/dcimgui/src -I$deps/janet-amalg -I$deps/tlsf -I$egl_include"
# MORK_SCRIPT_POOL points Janet's allocator at the script pool (janet/janetconf.h). sokol_imgui
# goes without sokol_app, which a headless run never starts.
defines="-DSOKOL_GLCORE -DSOKOL_DISABLE_WAYLAND -DMORK_SCRIPT_POOL -DSOKOL_IMGUI_NO_SOKOL_APP"
# sokol_app needs POSIX declarations such as clock_gettime, which strict C17 hides.
vendor_c="-std=gnu17 -w $opt $sanitize_vendor $includes $defines"
vendor_cxx="-std=c++17 -w $opt $sanitize_vendor -I$deps/dcimgui/src"
# TLSF is never instrumented: under ASan its bookkeeping lives in memory the pool poisons.
tlsf_c="-std=gnu17 -w $opt"
include_dir=$spike_out/include
own_c="-std=c17 -Wall -Wextra -Werror $opt $sanitize_own $includes -I$include_dir $defines"

# The Rust core: a static library and its header, which comes from the Rust source, never from a
# committed file. No zig cc is needed: a static library has no link step of its own and the core
# builds no C, and the host links it with the same system toolchain the sanitizers need.
cargo_dir=${CARGO_TARGET_DIR:-$build_root/cargo}
cargo build --quiet --release --manifest-path "$here/core/Cargo.toml" --target-dir "$cargo_dir"
mkdir -p "$include_dir"
(cd "$here/core" && cbindgen --quiet --config cbindgen.toml --output "$include_dir/mork_ui_core.h")
core_lib=$cargo_dir/release/libmork_ui_core.a

pids=""
# compile <compiler and flags> <source> <object>: in the background, skipped when up to date.
vendor() {
    flags=$1 src=$2 obj=$3
    [ "$obj" -nt "$src" ] && return
    $flags -c "$src" -o "$obj" &
    pids="$pids $!"
}
vendor "cc $vendor_c" "$here/src/vendor/sokol_impl.c" "$out/obj/sokol_impl.o"
vendor "cc $vendor_c" "$here/src/vendor/simgui_impl.c" "$out/obj/simgui_impl.o"
vendor "cc $vendor_c" "$deps/janet-amalg/janet.c" "$out/obj/janet.o"
vendor "cc $tlsf_c" "$deps/tlsf/tlsf.c" "$out/obj/tlsf.o"
for name in imgui imgui_draw imgui_tables imgui_widgets imgui_demo cimgui; do
    vendor "c++ $vendor_cxx" "$deps/dcimgui/src/$name.cpp" "$out/obj/$name.o"
done
for name in main surface egl imgui_window ui_supervisor script_worker janet_host janet_env script_pool ui_tree ui_value_janet ui_walk ui_leaves \
    ui_items draw_list_render draw_slot draw_item node_id value_text view_model view_model_janet inventory_model triple_buffer \
    spsc_ring clocks frame_stats options shot shot_input png; do
    cc $own_c -c "$here/src/$name.c" -o "$out/obj/$name.o" &
    pids="$pids $!"
done
for pid in $pids; do wait "$pid"; done

c++ $opt $sanitize_own -o "$out/ui-spike" "$out"/obj/*.o "$core_lib" \
    -lGL -lX11 -lXi -lXcursor -ldl -lpthread -lm -lrt
echo "built $out/ui-spike"
