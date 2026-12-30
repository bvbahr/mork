#!/usr/bin/env bash
# Serves the `play-new-ground` content set, `new-ground` with two zombies, on loopback and opens 1 or 2 windowed
# clients against it:
#   play-new-ground.sh [--fresh] [1|2] [wood|crags]
# Without a place it starts at the road spawn; `wood` starts in the hill wood (-1249, 3155) and `crags`
# at the boulders (-3584, -8704). Each place keeps its own world under $MORK_OUT/play-new-ground so
# `--fresh` on one leaves the others intact.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"

usage="usage: play-new-ground.sh [--fresh] [1|2] [wood|crags] (places: wood, crags; omit for default start)"
players=1
fresh=0
place=""
for arg in "$@"; do
    case "$arg" in
        1 | 2) players=$arg ;;
        --fresh) fresh=1 ;;
        wood | crags)
            if [ -n "$place" ]; then
                echo "play-new-ground: more than one place given ($place, $arg)" >&2
                echo "$usage" >&2
                exit 2
            fi
            place=$arg
            ;;
        *)
            echo "play-new-ground: unknown argument '$arg'" >&2
            echo "$usage" >&2
            exit 2
            ;;
    esac
done

set_dir=$(content_dir play-new-ground)
server_bin=$(server_binary linux)
client_bin=$(variant_dir linux)/client-window
[ -x "$server_bin" ] || { echo "play-new-ground: missing $server_bin (run mise run build)" >&2; exit 1; }
[ -x "$client_bin" ] || { echo "play-new-ground: missing $client_bin (run mise run build)" >&2; exit 1; }
[ -d "$assets_dir" ] || { echo "play-new-ground: missing $assets_dir (run mise run build)" >&2; exit 1; }

run=$out/play-new-ground
spawn_x=""
spawn_z=""
case "$place" in
    "") ;;
    wood) run=$out/play-new-ground/wood; spawn_x=-1249; spawn_z=3155 ;;
    crags) run=$out/play-new-ground/crags; spawn_x=-3584; spawn_z=-8704 ;;
esac

if [ "$fresh" -eq 1 ]; then
    rm -rf -- "$run/world" "$run/player-1" "$run/player-2"
fi
mkdir -p "$run/world" "$run/player-1" "$run/cache-1"
if [ "$players" -eq 2 ]; then
    mkdir -p "$run/player-2" "$run/cache-2"
fi

pipe_dir=$(mktemp -d)
remove_on_exit "$pipe_dir"

serve_dir=$set_dir
if [ -n "$place" ]; then
    serve_dir=$pipe_dir/content
    cp -R "$set_dir" "$serve_dir"
    jq --argjson x "$spawn_x" --argjson z "$spawn_z" \
        '.players.spawn_x = $x | .players.spawn_z = $z' \
        "$set_dir/server.json" > "$serve_dir/server.json"
fi

fifo=$pipe_dir/server.fifo
mkfifo "$fifo"
: > "$run/server.log"

"$server_bin" --content "$serve_dir" --data "$run/world" --listen 127.0.0.1:0 > "$fifo" 2>&1 &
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
    echo "play-new-ground: server did not start:" >&2
    cat "$run/server.log" >&2
    exit 1
fi
cat <&3 >> "$run/server.log" &
drainer=$!
stop_on_exit "$drainer"
exec 3<&-

echo "play-new-ground: listening on $address (world in $run/world, log in $run/server.log)"

client2=""
if [ "$players" -eq 2 ]; then
    "$client_bin" --assets "$assets_dir" --content "$serve_dir" \
        --player "$run/player-2" --cache "$run/cache-2" \
        --trust-key "$key" "$address" > "$run/client-2.log" 2>&1 &
    client2=$!
    stop_on_exit "$client2"
fi

status=0
"$client_bin" --assets "$assets_dir" --content "$serve_dir" \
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
