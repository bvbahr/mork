#!/bin/sh
# Prints the toolchain mise pins and fetches the pinned sokol and EGL headers into the build dir.
set -eu
. "$(dirname "$0")/env.sh"
zig version
rustc --version
cbindgen --version
if [ "$(git -C "$sokol" rev-parse HEAD 2>/dev/null || true)" != "$sokol_commit" ]; then
    mkdir -p "$sokol"
    git -C "$sokol" init -q
    git -C "$sokol" fetch -q --depth 1 "$sokol_url" "$sokol_commit"
    git -C "$sokol" checkout -q --detach FETCH_HEAD
fi
echo "sokol $sokol_commit"
if [ "$(cat "$egl_include/commit" 2>/dev/null || true)" != "$egl_registry_commit" ]; then
    for header in EGL/egl.h EGL/eglext.h EGL/eglplatform.h KHR/khrplatform.h; do
        mkdir -p "$egl_include/$(dirname "$header")"
        curl -fsSL -o "$egl_include/$header" "$egl_registry_url/$egl_registry_commit/api/$header"
    done
    echo "$egl_registry_commit" > "$egl_include/commit"
fi
echo "egl headers $egl_registry_commit"
