# Shared by the spike's scripts.

here=$(cd "$(dirname "$0")/.." && pwd)

# glibc floor for the Linux build. 2.31 is Debian 11 / Ubuntu 20.04.
linux_target=x86_64-linux-gnu.2.31
