# Sourced by the run scripts: starts spike servers and reports where they listen.
# Two instances with different capacities make the rejoin size a different session block.

run_dir=$out/run
mkdir -p "$run_dir"

# runner_for <variant>: how to execute that variant's binaries. Wine lacks the socket options
# quinn's default UDP layer insists on, so the core is told to use plain sockets there.
runner_for() {
    case "$1" in
        windows) echo env MORK_PLAIN_UDP=1 wine ;;
        *) echo "" ;;
    esac
}

server_binary() {
    case "$1" in
        windows) echo "$cargo_dir/x86_64-pc-windows-gnu/release/mork-server.exe" ;;
        *) echo "$cargo_dir/release/mork-server" ;;
    esac
}

# start_server <variant> <name> <chunk_slots> <actor_slots>
# Serves one session, then exits. Sets <name>_pid and <name>_addr.
start_server() {
    variant=$1 name=$2 chunk_slots=$3 actor_slots=$4
    log=$run_dir/server-$name.log
    # shellcheck disable=SC2046 # the runner is a command or empty
    timeout 60 $(runner_for "$variant") "$(server_binary "$variant")" --chunk-slots "$chunk_slots" \
        --actor-slots "$actor_slots" --sessions 1 > "$log" 2>&1 &
    eval "${name}_pid=$!"
    for _ in $(seq 100); do
        address=$(tr -d '\r' < "$log" | awk '/^listening /{print $2}')
        [ -n "$address" ] && { eval "${name}_addr=$address"; return; }
        sleep 0.1
    done
    echo "server $name did not start; log:" >&2
    cat "$log" >&2
    return 1
}

# wait_server <name>: fails if the server did not end after serving its session.
wait_server() {
    name=$1
    eval "pid=\$${name}_pid"
    wait "$pid" || { echo "server $name failed:" >&2; cat "$run_dir/server-$name.log" >&2; return 1; }
    grep -q '^session ' "$run_dir/server-$name.log" || { echo "server $name served nothing" >&2; return 1; }
}

digest_of() { tr -d '\r' | awk '/^worldgen-digest /{print $2}'; }
