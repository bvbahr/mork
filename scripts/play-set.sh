#!/usr/bin/env bash
# Serves a content set on loopback and opens 1 or 2 windowed clients against it:
#   play-set.sh <set> [--fresh] [1|2]
# The world and each player's key are kept under $MORK_OUT/play-<set> so save/rejoin works across
# runs; pass --fresh to start a clean world at the spawn spot.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

if [ "$#" -lt 1 ]; then
    echo "usage: play-set.sh <set> [--fresh] [1|2]" >&2
    exit 2
fi
set_name=$1
shift

players=1
fresh=0
for arg in "$@"; do
    case "$arg" in
        1 | 2) players=$arg ;;
        --fresh) fresh=1 ;;
        *)
            echo "usage: play-set.sh <set> [--fresh] [1|2]" >&2
            exit 2
            ;;
    esac
done

content_source "$set_name" > /dev/null
set_dir=$(content_dir "$set_name")
server_bin=$(server_binary linux)
client_bin=$(variant_dir linux)/client-window
[ -x "$server_bin" ] || { echo "play-set: missing $server_bin (run mise run build)" >&2; exit 1; }
[ -x "$client_bin" ] || { echo "play-set: missing $client_bin (run mise run build)" >&2; exit 1; }
[ -d "$assets_dir" ] || { echo "play-set: missing $assets_dir (run mise run build)" >&2; exit 1; }

run=$out/play-$set_name
if [ "$fresh" -eq 1 ]; then
    rm -rf -- "$run/world" "$run/player-1" "$run/player-2"
fi
mkdir -p "$run/world" "$run/player-1" "$run/cache-1"
if [ "$players" -eq 2 ]; then
    mkdir -p "$run/player-2" "$run/cache-2"
fi

pipe_dir=$(mktemp -d)
remove_on_exit "$pipe_dir"
fifo=$pipe_dir/server.fifo
mkfifo "$fifo"
: > "$run/server.log"

"$server_bin" --content "$set_dir" --data "$run/world" --listen 127.0.0.1:0 > "$fifo" 2>&1 &
server=$!
stop_on_exit "$server"

exec 3< "$fifo"
address=""
key=""
while IFS= read -r -t 30 -u 3 line; do
    printf '%s\n' "$line" >> "$run/server.log"
    case "$line" in
        "key "*) key=${line#key } ;;
        "listening "*)
            address=${line#listening }
            address=${address%% *}
            break
            ;;
    esac
done
if [ -z "$address" ] || [ -z "$key" ]; then
    exec 3<&-
    echo "play-set: server did not start:" >&2
    cat "$run/server.log" >&2
    exit 1
fi
cat <&3 >> "$run/server.log" &
drainer=$!
stop_on_exit "$drainer"
exec 3<&-

echo "play-set: listening on $address (set $set_name, world in $run/world, log in $run/server.log)"

client2=""
if [ "$players" -eq 2 ]; then
    "$client_bin" --assets "$assets_dir" --content "$set_dir" \
        --player "$run/player-2" --cache "$run/cache-2" \
        --trust-key "$key" "$address" > "$run/client-2.log" 2>&1 &
    client2=$!
    stop_on_exit "$client2"
fi

status=0
"$client_bin" --assets "$assets_dir" --content "$set_dir" \
    --player "$run/player-1" --cache "$run/cache-1" \
    --trust-key "$key" "$address" || status=$?

if [ -n "$client2" ]; then
    kill "$client2" 2> /dev/null || true
    wait "$client2" 2> /dev/null || true
fi
kill -INT "$server" 2> /dev/null || true
wait "$server" 2> /dev/null || true
wait "$drainer" 2> /dev/null || true
exit "$status"
