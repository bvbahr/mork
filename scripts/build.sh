#!/usr/bin/env bash
# Builds the core, its header, the server and the clients:
# `build.sh [linux|asan|windows] [--bundle [<identity file>]]`.
#   linux    zig cc, glibc floor from env.sh
#   asan     system gcc with ASan+UBSan, no windowed client: zig cc ships UBSan but cannot
#            link the ASan runtime
#   windows  zig cc, x86_64-windows-gnu; Rust's GNU target, zig as its linker; includes the
#            core's test binary for the Windows runner
# Client outputs: `client` (headless), `client-other-digest` (its test double for a mismatched
# header), `ui-test` and `unit-test` in every variant, `client-window` (sokol) except under asan;
# beside them, the licence of the font the client draws its text in; with linux, `window-close`,
# which closes a window as a window manager does (`tools/harness/src/window.rs`). --bundle, with linux only, adds
# the server's optimised world tests, `world-test`, which only a bundle runs, not the suite, and
# the release harness, `mork-harness`, which a bundle runs in place of a checkout's (env.sh's harness).
# The top of the variant's folder holds this build's files alone, which a bundle ships whole.
# The build also records the code it was made from beside the client and the server, and
# beside world-test when it made one, which the stamps of the runs name (`harness stamp`); a build that
# does not finish leaves none. A bundle build given an <identity file> also writes it there, for the
# caller that bundles it (bundle.sh, build_lock in env.sh).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
usage="usage: build.sh [linux|asan|windows] [--bundle [<identity file>]]"
variant=${1:-linux}
for_bundle=no
handed=""
case "${2:-}" in
    "") ;;
    --bundle) for_bundle=yes handed=${3:-} ;;
    *) echo "build: $usage" >&2; exit 2 ;;
esac
[ "$#" -le 2 ] || { [ "$#" -eq 3 ] && [ "$for_bundle" = yes ]; } || { echo "build: $usage" >&2; exit 2; }
[ "$for_bundle" = no ] || [ "$variant" = linux ] \
    || { echo "build: --bundle goes with linux, the bundle's variant" >&2; exit 2; }

headless_sources="platform budget core_digest crash_log launch visit admission visit_log report camera camera_view press_hold walk dig settle headless_main"
window_sources="core_digest crash_log launch report window_main shot png gpu display measure camera world_target gl light_check carried beams terrain block_mark_render dome_render ui_window"
# The UI host and the window's own text, which the windowed client runs and ui-test tests in every
# variant.
ui_sources="threads triple_buffer ui_pool ui_tree luau_env ui_script ui_view_model ui_host ui_render ui_input screen_text"
# What unit-test tests of the windowed client, compiled once and linked into both; the headless
# client also lists those of them it runs. The camera's view is apart from its placing (camera.c),
# which calls the core, so the terrain's cull is tested without the core library.
unit_tested_sources="platform budget display_line visit visit_log admission kit_keys panels figures mouse press_hold walk stretches squares_watch dig camera_view sky daylight dome haze tone block_mark terrain_cull actors_cull actors_render actors_scene beam_exposure settle shader_discards gpu_errors gl_needs crack_pattern plants_scene plants_render"
# The client's tests that need no display and no server (unit_test.h): the runner and each subject's
# checks, linked with the sources they test.
unit_sources="unit_test_main display_line_test visit_log_test admission_test kit_keys_test panels_test figures_test mouse_test press_hold_test walk_test stretches_test squares_watch_test dig_test sent_input terrain_cull_test actors_cull_test actors_scene_test beam_exposure_test settle_test shader_discards_test budget_test sky_test daylight_test dome_test haze_test tone_test block_mark_test gpu_errors_test gl_needs_test visit_test crack_pattern_test plants_scene_test"
# The checks every test binary counts (test_check.h), ui-test's and unit-test's.
check_sources="test_check"
build_window=yes
sokol=$(dep_dir sokol)

case "$variant" in
    linux)
        target_dir=$cargo_dir/release
        cargo_target=""
        cc="zig cc -target $linux_target"
        cxx="zig c++ -target $linux_target"
        opt="-O2 -g"
        cflags=$opt
        vendor_sanitize=""
        # Rust's std wants the unwinder (libgcc_s elsewhere); zig bundles libunwind.
        ldflags="-lpthread -ldl -lm -lunwind"
        # sokol_app's X11 and GL come from the system, wherever pkg-config says its distro keeps them;
        # zig's own libc headers stay first, so the system's are searched last.
        window_cflags="-DSOKOL_GLCORE"
        for include in $(PKG_CONFIG_ALLOW_SYSTEM_CFLAGS=1 pkg-config --cflags-only-I x11 xi xcursor gl); do
            window_cflags="$window_cflags -idirafter ${include#-I}"
        done
        window_ldflags=$(PKG_CONFIG_ALLOW_SYSTEM_LIBS=1 pkg-config --libs x11 xi xcursor gl)
        # window-close needs X alone, its headers searched last as above.
        x11_cflags=""
        for include in $(PKG_CONFIG_ALLOW_SYSTEM_CFLAGS=1 pkg-config --cflags-only-I x11); do
            x11_cflags="$x11_cflags -idirafter ${include#-I}"
        done
        x11_ldflags=$(PKG_CONFIG_ALLOW_SYSTEM_LIBS=1 pkg-config --libs x11)
        exe_suffix=""
        ;;
    asan)
        target_dir=$cargo_dir/release
        cargo_target=""
        cc="gcc"
        cxx="g++"
        build_window=no
        opt="-O1 -g -fno-omit-frame-pointer"
        cflags="$opt -fsanitize=address,undefined -fno-sanitize-recover=undefined"
        # UBSan stays off third-party code: its findings there are not ours to fix.
        vendor_sanitize="-fsanitize=address"
        ldflags="-lpthread -ldl -lm"
        exe_suffix=""
        ;;
    windows)
        target_dir=$cargo_dir/x86_64-pc-windows-gnu/release
        cargo_target="--target x86_64-pc-windows-gnu"
        cc="zig cc -target $windows_target"
        cxx="zig c++ -target $windows_target"
        opt="-O2 -g"
        cflags=$opt
        vendor_sanitize=""
        # What Rust's std and the sockets need from Windows, from `rustc --print native-static-libs`.
        # psapi for the client's resident memory, shell32 for its arguments as UTF-8.
        ldflags="-lws2_32 -luserenv -lbcrypt -lntdll -lunwind -lpsapi -lshell32"
        # Console subsystem with main(): the client prints to a terminal too.
        window_cflags="-DSOKOL_GLCORE -DSOKOL_WIN32_FORCE_MAIN"
        window_ldflags="-lopengl32 -lgdi32 -lole32 -luser32"
        exe_suffix=.exe
        ;;
    *) echo "build: unknown variant '$variant' (linux|asan|windows)" >&2; exit 2 ;;
esac

# One build of the checkout at a time (build_lock, env.sh).
build_lock_take build

# What is built is what the stamps of its runs name: the checkout must not move while it builds. The
# identity is sampled once, here: the build id the core announces and the identity files it leaves
# are both this one.
built_from=$(harness stamp identity)
# What the build ships announces the name of the identity it records as its build id: the server and
# the client's library each read MORK_BUILD_ID for themselves (core/src/identity/build_id.rs).
build_id=$(printf '%s\n' "$built_from" | harness stamp part - name)
# A build that fails part way leaves no identity to be mistaken for the one before it, and one
# without --bundle leaves no world-test identity, so a world-test left from an earlier build fails
# `harness stamp built` in bundle.sh and world.sh rather than ship or run as this build's.
rm -f "$(client_identity "$variant")" "$(server_identity "$variant")" "$(world_identity linux)"

"$here/scripts/header.sh"
"$here/scripts/deps.sh"

# The only release cargo environment: the tools run in the dev profile (`cargo run -p`). The
# variables below are part of what cargo checks a crate's freshness against, so a second release
# caller without them would rebuild this tree, and this build that one's, on every run.
# The linker wrapper and the C compiler cargo's build scripts use for ring's C and assembly.
# shellcheck disable=SC2086 # cargo_target is a flag pair or empty
(
    cd "$here"
    MORK_BUILD_ID=$build_id
    export MORK_BUILD_ID
    # The library carries the digest of the header just generated beside it (capi/build.rs).
    MORK_API_DIGEST=$(sed -nE 's/^#define MORK_API_DIGEST ([0-9]+)u$/\1/p' "$include_dir/mork_core.h")
    [ -n "$MORK_API_DIGEST" ] || { echo "build: the header carries no MORK_API_DIGEST" >&2; exit 1; }
    export MORK_API_DIGEST
    export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$here/scripts/zig-cc-linux.sh"
    export CC_x86_64_unknown_linux_gnu="$here/scripts/zig-cc-linux.sh"
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="$here/scripts/zig-cc-windows.sh"
    export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_RUSTFLAGS="-C dlltool=$here/scripts/zig-dlltool.sh"
    export CC_x86_64_pc_windows_gnu="$here/scripts/zig-cc-windows.sh"
    export AR_x86_64_pc_windows_gnu="$here/scripts/zig-ar.sh"
    # The world tests, optimised, for the runs on other machines (bundle-run.sh's `world`), and
    # the harness those runs are stamped and judged by, which a bundle cannot build.
    if [ "$for_bundle" = yes ]; then
        cargo test --release -p mork-server --test world --no-run --message-format=json > "$out/world-test.json"
        cargo build --release -p mork-harness
    elif [ "$variant" = windows ]; then
        cargo test --release $cargo_target -p mork-core --lib --no-run --message-format=json > "$out/core-test.json"
    fi
    # What ships, built after the tests: their build leaves a server with the tests' features (`test-hooks`) at the
    # path this one takes it from.
    # The library the C client links counts the process's heap with its own allocator; the Rust
    # binaries and tests that link the library do not take it.
    cargo build --release $cargo_target -p mork-capi -p mork-server --features mork-capi/heap-counts
)

dir=$(variant_dir "$variant")
mkdir -p "$dir"
# The files at the top of the variant's folder are this build's alone: one an earlier build made and
# this one no longer does would otherwise ship in a bundle (bundle.sh) under this build's identity.
find "$dir" -maxdepth 1 -type f -exec rm -f {} +

# The UI host's third-party code, in every variant: Luau's compiler and VM, Dear ImGui through
# dcimgui's C bindings, and TLSF, which manages the UI's block. TLSF is never instrumented: under
# ASan its bookkeeping lives in memory the pool poisons.
luau=$(dep_dir luau) dcimgui=$(dep_dir dcimgui) tlsf=$(dep_dir tlsf)
luau_sources=$(ls "$luau"/Common/src/*.cpp "$luau"/Ast/src/*.cpp "$luau"/Bytecode/src/*.cpp \
    "$luau"/Compiler/src/*.cpp "$luau"/VM/src/*.cpp)
luau_includes="-I$luau/Common/include -I$luau/Ast/include -I$luau/Bytecode/include -I$luau/Compiler/include \
-I$luau/VM/include -I$luau/VM/src"
# The demo is left out, its stubs kept; every allocation goes through the allocator the UI sets; the
# fonts Dear ImGui carries are left out, as the client draws its own alone.
imgui_defines="-DIMGUI_DISABLE_DEMO_WINDOWS -DIMGUI_DISABLE_DEFAULT_ALLOCATORS -DIMGUI_DISABLE_DEFAULT_FONT"
# The client's one font, which every binary that draws text carries: Dear ImGui reads it in place.
font=$(dep_dir intel-one-mono)/fonts/intel-one-mono-ttf
font_source=$("$here/scripts/embed.sh" "$font/IntelOneMono-Regular.ttf" ui_font_ttf)
# Procedural tree and rock meshes embedded in both unit-test and client-window.
plants_meshes=$("$here/scripts/plants.sh")
plants_source=$("$here/scripts/embed.sh" "$plants_meshes" plants_meshes_bin)
# shellcheck disable=SC2086 # the command is words
plants_object=$("$here/scripts/vendor.sh" "$variant" plants "$(cksum < "$plants_meshes")" \
    "$cc -std=c23 -w $opt" "$plants_source")
luau_config=$here/client/vendor/luau_config.h
# Each in an assignment of its own: one that holds several takes the last one's status alone, and a build
# would go on without the objects of another that failed.
# shellcheck disable=SC2086 # the sources are paths without spaces, the commands are words
luau_objects=$("$here/scripts/vendor.sh" "$variant" luau "$(dep_identity luau) $(cksum < "$luau_config")" \
    "$cxx -std=c++17 -w $opt $vendor_sanitize -include $luau_config $luau_includes" $luau_sources)
# shellcheck disable=SC2086 # the commands are words
imgui_objects=$("$here/scripts/vendor.sh" "$variant" imgui "$(dep_identity dcimgui)" \
    "$cxx -std=c++17 -w $opt $vendor_sanitize $imgui_defines" \
    "$dcimgui"/src/imgui.cpp "$dcimgui"/src/imgui_draw.cpp "$dcimgui"/src/imgui_tables.cpp \
    "$dcimgui"/src/imgui_widgets.cpp "$dcimgui"/src/imgui_demo.cpp "$dcimgui"/src/cimgui.cpp)
tlsf_objects=$("$here/scripts/vendor.sh" "$variant" tlsf "$(dep_identity tlsf)" "$cc -std=gnu17 -w $opt" "$tlsf"/tlsf.c)
font_object=$("$here/scripts/vendor.sh" "$variant" font "$(dep_identity intel-one-mono)" "$cc -std=c23 -w $opt" "$font_source")
vendor_objects="$luau_objects $imgui_objects $tlsf_objects $font_object"
# Its licence asks to travel with it: beside the binaries that carry it.
cp "$font/OFL.txt" "$dir/IntelOneMono-OFL.txt"
# Third-party headers are system headers to the strict warnings.
ui_includes="-isystem $luau/VM/include -isystem $luau/Compiler/include -isystem $dcimgui/src -isystem $tlsf"

# The client's own C sources are queued here and then compiled together (objects.sh): several at
# once, and only those whose inputs changed. A source that two sets of flags compile has an object
# in each set's folder, obj/<set>/, which is what each program links.
jobs=""
# queue <set> <source> <flags...>: a compile of the source into the set.
queue() {
    local set=$1 source=$2 name=${2##*/}
    shift 2
    jobs+="$dir/obj/$set/${name%.c}.o $source $cc $*"$'\n'
}
# compile <set> <names> <flags...>: first-party code, held to the strict warnings.
compile() {
    local set=$1 names=$2 name
    shift 2
    for name in $names; do
        # shellcheck disable=SC2086 # the flags are words
        queue "$set" "$here/client/src/$name.c" -std=c23 -Wall -Wextra -Wpedantic -Werror $cflags "$@" \
            -I"$include_dir" -I"$here/client/src"
    done
}
# objects <set> <names...>: prints the object paths.
objects() { local set=$1 name; shift; for name in "$@"; do printf '%s ' "$dir/obj/$set/$name.o"; done; }

compile headless "$headless_sources"

# The headless client again, against a copy of the header that carries another digest, linked with
# the same core: `harness run client-test` shows that it stops before the core writes anything.
other_include=$dir/other-digest-include
mkdir -p "$other_include"
digest=$(sed -nE 's/^#define MORK_API_DIGEST ([0-9]+)u$/\1/p' "$include_dir/mork_core.h")
sed -E "s/^#define MORK_API_DIGEST [0-9]+u$/#define MORK_API_DIGEST $(((digest + 1) % 4294967296))u/" \
    "$include_dir/mork_core.h" > "$other_include/mork_core.h"
if cmp -s "$include_dir/mork_core.h" "$other_include/mork_core.h"; then
    echo "build: the header's copy for the other digest carries the same one" >&2
    exit 1
fi
compile other-digest "$headless_sources" -I"$other_include"

compile check "$check_sources"
# The renderer and its test name sokol's types, whose calls the test stands in for.
# visit_test reads the screen an ended visit is shown; ui_view_model is also ui_sources', which the window links.
compile unit "$unit_tested_sources $unit_sources ui_view_model" -isystem "$sokol"
# shellcheck disable=SC2086 # the flags are words
compile ui "$ui_sources ui_test_main" $ui_includes

if [ "$build_window" = yes ]; then
    # sokol is third-party: its own relaxed flags, never with -Werror, and its headers are system
    # headers to the strict warnings.
    # shellcheck disable=SC2086
    queue sokol "$here/client/vendor/sokol_impl.c" -std=gnu17 -w $cflags $window_cflags \
        -I"$sokol" -I"$sokol/util" -I"$dcimgui/src"
    # shellcheck disable=SC2086
    compile window "$window_sources" -isystem "$sokol" -isystem "$sokol/util" $ui_includes $window_cflags
fi

# The window's close as a window manager sends it, for the scripts that end a played window the way
# its player does: X's, so Linux's alone.
# shellcheck disable=SC2086
[ "$variant" != linux ] || compile x11 window_close_main $x11_cflags

printf %s "$jobs" | "$here/scripts/objects.sh"

# shellcheck disable=SC2046,SC2086
$cc $cflags -o "$dir/client$exe_suffix" $(objects headless $headless_sources) "$target_dir/libmork_capi.a" $ldflags
built="$dir/client$exe_suffix"

# shellcheck disable=SC2046,SC2086
$cc $cflags -o "$(other_digest_client_binary "$variant")" $(objects other-digest $headless_sources) \
    "$target_dir/libmork_capi.a" $ldflags
built="$built, $(other_digest_client_binary "$variant")"

# shellcheck disable=SC2046,SC2086
$cc $cflags -o "$dir/unit-test$exe_suffix" $(objects unit $unit_sources) $(objects check $check_sources) \
    $(objects unit $unit_tested_sources ui_view_model) "$plants_object" $ldflags
built="$built, $dir/unit-test$exe_suffix"

# Linked as C++, which Luau and Dear ImGui are written in.
# shellcheck disable=SC2046,SC2086
$cxx $cflags -o "$dir/ui-test$exe_suffix" $(objects ui ui_test_main) $(objects check $check_sources) \
    $(objects unit platform) $(objects headless core_digest) $(objects unit panels) $(objects ui $ui_sources) \
    $vendor_objects "$target_dir/libmork_capi.a" $ldflags
built="$built, $dir/ui-test$exe_suffix"

if [ "$build_window" = yes ]; then
    # shellcheck disable=SC2046,SC2086
    $cxx $cflags -o "$dir/client-window$exe_suffix" $(objects window $window_sources) \
        $(objects unit $unit_tested_sources) $(objects ui $ui_sources) $(objects sokol sokol_impl) \
        "$plants_object" $vendor_objects "$target_dir/libmork_capi.a" $ldflags $window_ldflags
    built="$built and $dir/client-window$exe_suffix"
fi

if [ "$variant" = linux ]; then
    # shellcheck disable=SC2046,SC2086
    $cc $cflags -o "$dir/window-close" $(objects x11 window_close_main) $x11_ldflags
    built="$built, $dir/window-close"
fi

# The checkout must not have moved while it was built.
harness stamp unmoved "$built_from"

built="$built and $target_dir/mork-server$exe_suffix"
if [ "$variant" = windows ]; then
    # Only the test target has an executable in this --lib build, not its dependencies.
    core_test=$(sed -n 's/.*"executable":"\([^"]*\)".*/\1/p' "$out/core-test.json")
    cp "$core_test" "$dir/core-test.exe"
    built="$built and $dir/core-test.exe"
fi
if [ "$variant" = linux ]; then
    if [ "$for_bundle" = yes ]; then
        # The test binary the build just made names itself in the build's messages, among the
        # binaries it built for it.
        world_test=$(sed -n '/"kind":\["test"\]/s/.*"executable":"\([^"]*\)".*/\1/p' "$out/world-test.json")
        [ -f "$world_test" ] || { echo "build: the world tests were not built" >&2; exit 1; }
        cp "$world_test" "$dir/world-test"
        cp "$target_dir/mork-harness" "$dir/mork-harness"
        built="$built, for the bundle $dir/world-test and $dir/mork-harness"
    fi
    # Every program the build leaves at the top of the variant's folder ships in a bundle
    # (bundle.sh), so each is held to the floor, as is the server.
    # shellcheck disable=SC2046 # the paths have no spaces
    "$here/scripts/glibc-floor.sh" $(find "$dir" -maxdepth 1 -type f -perm -u+x) "$target_dir/mork-server"
fi
# Last, so that a build that fails any check leaves no identity.
printf '%s\n' "$built_from" | tee "$(client_identity "$variant")" > "$(server_identity "$variant")"
[ "$for_bundle" = no ] || printf '%s\n' "$built_from" > "$(world_identity linux)"
# Handed over while this build still holds build_lock, so the caller names this build and not one
# that runs after it.
[ -z "$handed" ] || printf '%s\n' "$built_from" > "$handed"

echo "built $built"
