# Shared by the spike's scripts: where its dependencies and builds go. Everything is under
# MORK_BUILD, which the root mise.toml sets; run outside mise, that is the checkout's build/ folder.

here=$(cd "$(dirname "$0")/.." && pwd)
build_root=${MORK_BUILD:-$(cd "$here/../.." && pwd)/build}
deps=$build_root/deps
spike_out=$build_root/ui-spike

# The client binary of a build variant.
client_of() { echo "$spike_out/$1/ui-spike"; }
