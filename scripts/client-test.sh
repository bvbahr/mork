#!/bin/sh
# Drives the headless C client against a real server: `client-test.sh [linux|asan|windows]`.
# Three scenarios: a clean visit, a visit over a slow and lossy link, and a deliberate crash that
# must leave a crash log. Windows runs under wine, which is opt-in (see the run task).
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

# start_server <name> [server flags]: serves one session, then exits. Sets <name>_pid and <name>_addr.
start_server() {
    name=$1
    shift
    log=$run_dir/server-$name.log
    # shellcheck disable=SC2086 # the runner is a command or empty
    timeout 60 $runner "$server" --listen 127.0.0.1:0 --sessions 1 "$@" > "$log" 2>&1 &
    eval "${name}_pid=$!"
    for _ in $(seq 100); do
        address=$(tr -d '\r' < "$log" | awk '/^listening /{print $2}')
        if [ -n "$address" ]; then
            eval "${name}_addr=$address"
            return
        fi
        sleep 0.1
    done
    echo "server $name did not start; log:" >&2
    cat "$log" >&2
    return 1
}

# stop_server <name>: fails unless the server ended cleanly after serving its session.
stop_server() {
    eval "pid=\$$1_pid"
    wait "$pid" || { echo "server $1 failed:" >&2; cat "$run_dir/server-$1.log" >&2; return 1; }
    grep -q 'sessions' "$run_dir/server-$1.log" || { echo "server $1 reported nothing" >&2; return 1; }
}

# visit <name> [client flags]: one visit to a fresh server.
visit() {
    name=$1
    shift
    start_server "$name"
    eval "address=\$${name}_addr"
    # shellcheck disable=SC2086
    timeout 60 $runner "$client" "$@" "$address" > "$run_dir/client-$name.log" 2>&1 \
        || { echo "FAIL: client $name:" >&2; cat "$run_dir/client-$name.log" >&2; return 1; }
    tr -d '\r' < "$run_dir/client-$name.log" | grep -q '^visit-result OK' \
        || { echo "FAIL: client $name did not report OK" >&2; return 1; }
    stop_server "$name"
    echo "ok: $name"
}

visit clean --ticks 10
visit conditioned --ticks 10 --latency-ms 20 --loss-permille 200 --seed 7

# The crash must end the process abnormally and leave a record.
crash_log=$run_dir/crash.log
start_server crash
set +e
# shellcheck disable=SC2086
timeout 60 $runner "$client" --crash-log "$crash_log" --crash-test "$crash_addr" > /dev/null 2>&1
status=$?
set -e
kill "$crash_pid" 2> /dev/null || true
wait "$crash_pid" 2> /dev/null || true
[ "$status" -ne 0 ] || { echo "FAIL: the crash test exited cleanly" >&2; exit 1; }
grep -q 'mork-client FATAL' "$crash_log" || { echo "FAIL: no crash record in $crash_log" >&2; exit 1; }
echo "ok: crash log"
