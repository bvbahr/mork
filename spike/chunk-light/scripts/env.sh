# Shared by the spike's scripts; run them through mise, which sets the build locations.

here=$(cd "$(dirname "$0")/.." && pwd)

# glibc floor for the Linux build. 2.31 is Debian 11 / Ubuntu 20.04.
linux_target=x86_64-linux-gnu.2.31

out=${CHUNK_LIGHT_BUILD:?run through mise, which sets CHUNK_LIGHT_BUILD}
target_dir=${CARGO_TARGET_DIR:?run through mise, which sets CARGO_TARGET_DIR}
