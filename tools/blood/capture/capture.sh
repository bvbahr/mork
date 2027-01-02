#!/usr/bin/env bash
# Captures what this checkout's client gives the GPU (README.md) into <folder>, made if need be,
# drawn in software under a virtual X server: `capture.sh <folder> [<set>]`. Needs a build with the
# reference machine's view, the 128 m one: `MORK_MEASURED_VIEW=reference-machine mise run build`.
# The server's and client's logs go beside the folder, as <folder>.server.log and
# <folder>.client.log.
set -euo pipefail
shopt -s inherit_errexit
# env.sh finds the checkout from $0, as for a script in scripts/.
root=$(cd "$(dirname "$0")/../../.." && pwd)
BASH_ARGV0=$root/scripts/capture.sh
. "$root/scripts/env.sh"

if [ "$#" -lt 1 ] || [ "$#" -gt 2 ]; then
    echo "usage: capture.sh <folder> [<set>]" >&2
    exit 2
fi
mkdir -p "$1"
folder=$(cd "$1" && pwd)
select_content_tree "$reference_view"
set_dir=$(content_dir "${2:-trial-new-ground}")
server_bin=$(server_binary linux)
client_bin=$(variant_dir linux)/client-window
for built in "$server_bin" "$client_bin"; do
    [ -x "$built" ] || { echo "capture: missing $built: build first" >&2; exit 1; }
done

# A world and a player of the run's own, so that every capture starts alike.
work=$(mktemp -d -p "$(dirname "$folder")" capture-run.XXXXXX)
remove_on_exit "$work"
mkdir "$work/world" "$work/player" "$work/cache"
mkfifo "$work/server.fifo"
"$server_bin" --content "$set_dir" --data "$work/world" --listen 127.0.0.1:0 > "$work/server.fifo" 2>&1 &
stop_on_exit "$!"
exec 3< "$work/server.fifo"
address=""
key=""
: > "$folder.server.log"
while IFS= read -r -t 60 -u 3 line; do
    printf '%s\n' "$line" >> "$folder.server.log"
    case "$line" in
        "key "*) key=${line#key } ;;
        "listening "*)
            address=${line#listening }
            address=${address%% *}
            break
            ;;
    esac
done
[ -n "$address" ] && [ -n "$key" ] || { echo "capture: the server did not start: see $folder.server.log" >&2; exit 1; }
cat <&3 >> "$folder.server.log" &
stop_on_exit "$!"
exec 3<&-

status=0
env -u DISPLAY vblank_mode=0 timeout 20m xvfb-run -a -s "-screen 0 3840x2160x24 -nolisten tcp" \
    "$client_bin" --assets "$assets_dir" --content "$set_dir" --player "$work/player" --cache "$work/cache" \
    --trust-key "$key" --capture "$folder" "$address" > "$folder.client.log" 2>&1 || status=$?
[ "$status" -eq 0 ] || { echo "capture: the client exited $status: see $folder.client.log" >&2; exit "$status"; }
rg --no-line-number '^(gpu |capture:)' "$folder.client.log"
