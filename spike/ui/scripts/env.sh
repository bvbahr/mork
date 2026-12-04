# Shared by the spike's scripts: where its dependencies and builds go. Everything is under
# MORK_BUILD, which the root mise.toml sets; run outside mise, that is the checkout's build/ folder.

here=$(cd "$(dirname "$0")/.." && pwd)
build_root=${MORK_BUILD:-$(cd "$here/../.." && pwd)/build}
deps=$build_root/deps
spike_out=$build_root/ui-spike

# The Khronos EGL headers, pinned as chunk-light pins them; setup fetches them into the deps dir.
# The client loads libEGL itself, so hosts need no EGL development package.
egl_registry_url=https://raw.githubusercontent.com/KhronosGroup/EGL-Registry
egl_registry_commit=aa39a34729e6d20b0b982e279c351976a5c91075
egl_include=$deps/egl/include

# The client binary of a build variant.
client_of() { echo "$spike_out/$1/ui-spike"; }

# The status the client exits with when a headless run finds no hardware GPU.
client_no_gpu=3

# Settles how the shots under the calling script render, once for all of them: headless on a
# hardware GPU, unpaced by any display, or, with none, in a window under one virtual X server, as
# which it runs the caller again. `render_shots <variant> "$0" "$@"`, before the caller's first shot.
render_shots() {
    variant_probed=$1
    shift
    if [ -z "${SHOT_RENDER:-}" ]; then
        probe_status=0
        SHOT_RENDER=headless "$here/scripts/shot.sh" "$variant_probed" "$spike_out/$variant_probed/probe.png" \
            --frames 3 > /dev/null 2>&1 || probe_status=$?
        case $probe_status in
            0) SHOT_RENDER=headless ;;
            "$client_no_gpu") SHOT_RENDER=window ;;
            *) echo "shots: a headless shot failed with status $probe_status" >&2; exit 1 ;;
        esac
        export SHOT_RENDER
    fi
    if [ "$SHOT_RENDER" = window ] && [ -z "${SHOT_DISPLAY:-}" ]; then exec "$here/scripts/xvfb.sh" "$@"; fi
}
