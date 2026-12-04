# Shared by the spike's scripts; run them through mise, which sets the build locations.

here=$(cd "$(dirname "$0")/.." && pwd)

# glibc floor for the Linux build. 2.31 is Debian 11 / Ubuntu 20.04.
linux_target=x86_64-linux-gnu.2.31

out=${CHUNK_LIGHT_BUILD:?run through mise, which sets CHUNK_LIGHT_BUILD}
target_dir=${CARGO_TARGET_DIR:?run through mise, which sets CARGO_TARGET_DIR}

# The client's build: the core's header and staticlib, objects and the binary.
client_dir=$out/client
client=$client_dir/chunk-light-client

# sokol, pinned; setup fetches it into the build dir.
sokol_url=https://github.com/floooh/sokol
sokol_commit=53d67d8a17025a75110f77acc805bfbba05e8e80
sokol=$out/deps/sokol

# The Khronos EGL headers, pinned; setup fetches them into the build dir. The client loads libEGL
# itself, so hosts need no EGL development package.
egl_registry_url=https://raw.githubusercontent.com/KhronosGroup/EGL-Registry
egl_registry_commit=aa39a34729e6d20b0b982e279c351976a5c91075
egl_include=$out/deps/egl/include

# The status the client exits with when a headless run finds no hardware GPU.
client_no_gpu=3

# Runs the client non-interactively (`run_client --check`): headless on a hardware GPU through
# EGL, so no compositor paces its frames; with no hardware GPU, in the host's display, or with
# none, in a virtual one, where GL renders in software, so its GPU times are not the hardware's.
# Says which ran.
run_client() {
    echo "display: headless on a hardware GPU through EGL"
    status=0
    "$client" --headless "$@" || status=$?
    if [ "$status" -ne "$client_no_gpu" ]; then
        return "$status"
    fi
    if [ -n "${DISPLAY:-}" ]; then
        echo "display: no hardware GPU; the host's, $DISPLAY"
        "$client" "$@"
    else
        echo "display: no hardware GPU; Xvfb, software GL"
        xvfb-run -a -s "-screen 0 1280x720x24" "$client" "$@"
    fi
}
