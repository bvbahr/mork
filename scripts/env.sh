# shellcheck shell=sh disable=SC2034 # the variables are used by the scripts that source this
# Sourced by the build scripts: where things live. Everything generated goes under MORK_OUT, the
# checkout's own folder inside MORK_BUILD. mise.toml sets it, always from the checkout's own path;
# the fallback keys it the same way (the first 12 hex digits of the SHA-256 of the checkout's path,
# as mise's `hash(len=12)`) for scripts run outside mise, which may pass their own MORK_OUT.

here=$(cd "$(dirname "$0")/.." && pwd)
build_root=${MORK_BUILD:-$here/build}
out=${MORK_OUT:-$build_root/$(printf %s "$here" | sha256sum | cut -c1-12)}
include_dir=$out/include
cargo_dir=${CARGO_TARGET_DIR:-$out/cargo}
deps_dir=$out/deps
run_dir=$out/run
# The pinned skelly-assets packs, unpacked for the client to load (`mork-assets unpack`).
assets_dir=$out/assets

# glibc floor for the Linux build: Debian 11 / Ubuntu 20.04. The binary runs on any glibc at least
# that new, while cargo builds against the host's Rust std. The build checks the floor held.
glibc_floor=2.31
linux_target=x86_64-linux-gnu.$glibc_floor
windows_target=x86_64-windows-gnu

variant_dir() { echo "$out/$1"; }

# The headless client's binary for a variant.
client_binary() {
    case "$1" in
        windows) echo "$(variant_dir windows)/client.exe" ;;
        *) echo "$(variant_dir "$1")/client" ;;
    esac
}

server_binary() {
    case "$1" in
        windows) echo "$cargo_dir/x86_64-pc-windows-gnu/release/mork-server.exe" ;;
        *) echo "$cargo_dir/release/mork-server" ;;
    esac
}

# Where a build records the identity of what it built (stamp.sh): beside the client and beside the
# server, which the variants may share. A measurement needs both to name the same code.
client_identity() { echo "$(variant_dir "$1")/identity"; }
server_identity() { echo "$(dirname "$(server_binary "$1")")/identity"; }
# The optimised world scenarios are a third artefact, with an identity of their own beside them.
world_identity() { echo "$(variant_dir "$1")/world-test.identity"; }
