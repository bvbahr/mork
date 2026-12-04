# Shared by the spike's scripts. Everything they write is under MORK_BUILD, which the root mise.toml sets.

here=$(cd "$(dirname "$0")/.." && pwd)
: "${MORK_BUILD:?run the spike's scripts through mise, which sets MORK_BUILD}"
out=$MORK_BUILD/actors
deps=$MORK_BUILD/deps
include_dir=$out/include
client_dir=$out/client
sokol=$deps/sokol
egl_headers=$deps/egl/api

# glibc floor for the Linux build. 2.31 is Debian 11 / Ubuntu 20.04.
linux_target=x86_64-linux-gnu.2.31
