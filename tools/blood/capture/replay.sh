#!/usr/bin/env bash
# Builds replay.c against this checkout's core header and runs it on a capture, drawn in software
# under a virtual X server: `replay.sh <capture folder> <output folder> [--wrong <uniform>]`. Needs
# the header a build writes (`mise run build`). The program is left as <output folder>/replay, to be
# run elsewhere, as under `replay <capture folder> <output folder>` on a real display.
set -euo pipefail
shopt -s inherit_errexit
# env.sh finds the checkout from $0, as for a script in scripts/.
root=$(cd "$(dirname "$0")/../../.." && pwd)
BASH_ARGV0=$root/scripts/replay.sh
. "$root/scripts/env.sh"

if [ "$#" -lt 2 ]; then
    echo "usage: replay.sh <capture folder> <output folder> [--wrong <uniform>]" >&2
    exit 2
fi
capture=$(cd "$1" && pwd)
mkdir -p "$2"
output=$(cd "$2" && pwd)
shift 2
[ -f "$include_dir/mork_core.h" ] || { echo "replay: no $include_dir/mork_core.h: build first" >&2; exit 1; }

flags=()
for include in $(PKG_CONFIG_ALLOW_SYSTEM_CFLAGS=1 pkg-config --cflags-only-I x11 gl); do
    flags+=(-idirafter "${include#-I}")
done
read -r -a libraries <<< "$(PKG_CONFIG_ALLOW_SYSTEM_LIBS=1 pkg-config --libs x11 gl)"
client=$here/client/src
zig cc -target "$linux_target" -std=c23 -O2 -Wall -Wextra -Wpedantic -Werror -I"$include_dir" -I"$client" \
    "${flags[@]}" -o "$output/replay" "$here/tools/blood/capture/replay.c" "$client/terrain_cull.c" \
    "$client/camera_view.c" "$client/png.c" "$client/platform.c" "${libraries[@]}" -lm

env -u DISPLAY vblank_mode=0 timeout 10m xvfb-run -a -s "-screen 0 3840x2160x24 -nolisten tcp" \
    "$output/replay" "$capture" "$output" "$@"
