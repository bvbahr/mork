# Shared by the spike's scripts: paths and the zig cc invocations.

here=$(cd "$(dirname "$0")/.." && pwd)
out=/scratch/agent2/mork/build/stack-spike
include_dir=$out/include
cargo_dir=${CARGO_TARGET_DIR:-$out/cargo}

# glibc floor for the Linux build. 2.31 is Debian 11 / Ubuntu 20.04; the linux-gnu stub lets
# the binary run on any glibc at least that new while we build against the host's Rust std.
linux_target=x86_64-linux-gnu.2.31
windows_target=x86_64-windows-gnu

# Where each variant puts its binaries.
variant_dir() { echo "$out/$1"; }
