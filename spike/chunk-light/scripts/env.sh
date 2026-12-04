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

# Runs the client with a display: the host's, or a virtual one where there is none (GL then
# renders in software, so its GPU times are not the hardware's).
with_display() {
    if [ -n "${DISPLAY:-}" ]; then
        "$@"
    else
        xvfb-run -a -s "-screen 0 1280x720x24" "$@"
    fi
}
