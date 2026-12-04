# Shared by the spike's scripts: where build output goes, and the C toolchain per variant.

here=$(cd "$(dirname "$0")/.." && pwd)
# MORK_BUILD is each host's choice; the default is the checkout's ignored build folder.
build_root=${MORK_BUILD:-$here/../../build}
out=$build_root/workers
include_dir=$out/include

# glibc floor of the zig build, as in spike/stack: Debian 11 / Ubuntu 20.04 and newer.
linux_target=x86_64-linux-gnu.2.31
rust_target=x86_64-unknown-linux-gnu

# Rust code compiled with a sanitizer needs nightly-only flags and std built from source.
# RUSTC_BOOTSTRAP lets the pinned stable compiler take them without a second toolchain.
cargo_sanitized() {
    sanitizer=$1
    shift
    RUSTC_BOOTSTRAP=1 \
    RUSTFLAGS="-Zsanitizer=$sanitizer -Cdebug-assertions=on -Coverflow-checks=on" \
        cargo build --release --features debug-api -p mork-core \
        -Zbuild-std=std,panic_abort --target "$rust_target" --target-dir "$out/cargo-$sanitizer" "$@"
}
