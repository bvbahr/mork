#!/bin/sh
# Drives the headless C client against a real server: `client-test.sh [linux|asan|windows]`.
# Three scenarios: a clean visit, a visit over a slow and lossy link, and a deliberate crash that
# must leave a crash log. Windows runs under wine, which is opt-in (MORK_WINE=1 for the suite).
set -eu
. "$(dirname "$0")/env.sh"
variant=${1:-linux}
run_dir=$run_dir/client-$variant
rm -rf "$run_dir"
mkdir -p "$run_dir"
cd "$here"

# Wine lacks the socket options quinn's default UDP layer insists on, so the core is told to use
# plain sockets there.
runner=""
[ "$variant" = windows ] && runner="env MORK_PLAIN_UDP=1 wine"
client=$(client_binary "$variant")
server=$(server_binary "$variant")

# A scenario that fails must not leave its server behind.
server_pid=""
trap '[ -z "$server_pid" ] || kill "$server_pid" 2> /dev/null || true' EXIT

# start_server <name>: serves one session, then exits. Sets server_pid, server_log and server_addr.
start_server() {
    server_log=$run_dir/server-$1.log
    # shellcheck disable=SC2086 # the runner is a command or empty
    timeout 60 $runner "$server" --listen 127.0.0.1:0 --sessions 1 > "$server_log" 2>&1 &
    server_pid=$!
    for _ in $(seq 100); do
        server_addr=$(tr -d '\r' < "$server_log" | awk '/^listening /{print $2}')
        [ -z "$server_addr" ] || return 0
        sleep 0.1
    done
    echo "server $1 did not start; log:" >&2
    cat "$server_log" >&2
    return 1
}

# stop_server: fails unless the server ended cleanly after serving its session.
stop_server() {
    wait "$server_pid" || { echo "the server failed:" >&2; cat "$server_log" >&2; return 1; }
    # The visit ended with a goodbye, not by the connection timing out.
    grep -q '^sessions: started 1 clean 1 lost 0' "$server_log" \
        || { echo "the server did not count a clean session:" >&2; cat "$server_log" >&2; return 1; }
}

# visit <name> [client flags]: one visit to a fresh server.
visit() {
    name=$1
    shift
    start_server "$name"
    # shellcheck disable=SC2086
    timeout 60 $runner "$client" "$@" "$server_addr" > "$run_dir/client-$name.log" 2>&1 \
        || { echo "FAIL: client $name:" >&2; cat "$run_dir/client-$name.log" >&2; return 1; }
    tr -d '\r' < "$run_dir/client-$name.log" | grep -q '^visit-result OK' \
        || { echo "FAIL: client $name did not report OK" >&2; return 1; }
    stop_server
    echo "ok: $name"
}

visit clean --ticks 10
visit conditioned --ticks 10 --latency-ms 20 --loss-permille 200 --seed 7

# The crash must end the process abnormally and leave a record.
crash_log=$run_dir/crash.log
start_server crash
set +e
# shellcheck disable=SC2086
timeout 60 $runner "$client" --crash-log "$crash_log" --crash-test "$server_addr" > /dev/null 2>&1
status=$?
set -e
[ "$status" -ne 0 ] || { echo "FAIL: the crash test exited cleanly" >&2; exit 1; }
grep -q 'mork-client FATAL' "$crash_log" || { echo "FAIL: no crash record in $crash_log" >&2; exit 1; }
echo "ok: crash log"
