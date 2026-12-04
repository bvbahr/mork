# shellcheck shell=sh disable=SC2034 # the variables are used by the scripts that source this
# Sourced by the build scripts: where things live. Everything generated goes under MORK_BUILD.

here=$(cd "$(dirname "$0")/.." && pwd)
out=${MORK_BUILD:-$here/build}
include_dir=$out/include
cargo_dir=${CARGO_TARGET_DIR:-$out/cargo}
deps_dir=$out/deps
run_dir=$out/run

# glibc floor for the Linux build: Debian 11 / Ubuntu 20.04. The binary runs on any glibc at least
# that new, while cargo builds against the host's Rust std.
linux_target=x86_64-linux-gnu.2.31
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
