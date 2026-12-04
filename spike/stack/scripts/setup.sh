#!/bin/sh
# Checks the toolchain. cbindgen is system-installed and version-pinned, not fetched here.
set -eu
want_cbindgen=0.27.0

have=$(cbindgen --version 2>/dev/null | awk '{print $2}') || true
if [ "$have" != "$want_cbindgen" ]; then
    echo "setup: cbindgen $want_cbindgen is required, found '${have:-none}'" >&2
    exit 1
fi
echo "cbindgen $have"
zig version
rustc --version
rustup target list --installed | grep -qx x86_64-pc-windows-gnu || {
    echo "setup: rust target x86_64-pc-windows-gnu missing (mise install)" >&2
    exit 1
}
echo "windows target present"
