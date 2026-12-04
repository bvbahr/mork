#!/bin/sh
# Drives the headless C client against a real server: `client-test.sh [linux|asan|windows]`.
# Five scenarios: a clean visit, a visit over a slow and lossy link, a join the client refuses, and
# two abrupt ends that the server must count as lost sessions and survive, by serving one more
# visit: a deliberate crash, which must also leave a crash log, and a SIGKILL. Windows runs under
# wine, which is opt-in (MORK_WINE=1 for the suite).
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

# A scenario that fails must not leave its server, or the client it is to kill, behind.
server_pid=""
killed_pid=""
trap '[ -z "$server_pid" ] || kill "$server_pid" 2> /dev/null || true
      [ -z "$killed_pid" ] || kill "$killed_pid" 2> /dev/null || true' EXIT

# start_server <name> [sessions [content folder]]: serves that many sessions (one by default), then
# exits, on the shipped content unless a folder says otherwise. Sets server_pid, server_log and
# server_addr.
start_server() {
    server_log=$run_dir/server-$1.log
    # The background server truncates its log only once it runs; a log left by an earlier run would
    # name that run's address until then.
    rm -f -- "$server_log"
    # shellcheck disable=SC2086 # the runner is a command or empty
    timeout 60 $runner "$server" --listen 127.0.0.1:0 --sessions "${2:-1}" --content "${3:-content}" > "$server_log" 2>&1 &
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

# stop_server <started> <clean> <declined> <lost>: fails unless the server ended without failing,
# having counted its sessions as given. A clean one ended with a goodbye, not by timing out.
stop_server() {
    wait "$server_pid" || { echo "the server failed:" >&2; cat "$server_log" >&2; return 1; }
    grep -q "^sessions: started $1 clean $2 declined $3 lost $4" "$server_log" \
        || { echo "the server did not count $1 started, $2 clean, $3 declined, $4 lost:" >&2; cat "$server_log" >&2; return 1; }
}

# run_client <name> [client flags]: one visit to the current server, which must report OK.
run_client() {
    name=$1
    shift
    # shellcheck disable=SC2086
    timeout 60 $runner "$client" "$@" "$server_addr" > "$run_dir/client-$name.log" 2>&1 \
        || { echo "FAIL: client $name:" >&2; cat "$run_dir/client-$name.log" >&2; return 1; }
    tr -d '\r' < "$run_dir/client-$name.log" | grep -q '^visit-result OK' \
        || { echo "FAIL: client $name did not report OK" >&2; return 1; }
}

# visit <name> [client flags]: one visit to a fresh server.
visit() {
    start_server "$1"
    run_client "$@"
    stop_server 1 1 0 0
    echo "ok: $1"
}

visit clean --ticks 10
visit conditioned --ticks 10 --latency-ms 20 --loss-permille 200 --seed 7

# A server whose content packs differ from the client's refuses the join, and the player is told
# why in the words of the client's content, not that the connection failed. The server counts the
# decline by its reason, and nothing else. Its content is the shipped content with the skewed
# folder's assets laid over it.
skewed_content=$run_dir/skewed-content
cp -R content "$skewed_content"
cp scripts/test-content-skewed/assets.json "$skewed_content/"
start_server refused 1 "$skewed_content"
set +e
# shellcheck disable=SC2086
timeout 60 $runner "$client" --ticks 10 "$server_addr" > "$run_dir/client-refused.log" 2>&1
status=$?
set -e
[ "$status" -eq 1 ] || { echo "FAIL: a refused join ended with status $status, not 1" >&2; exit 1; }
tr -d '\r' < "$run_dir/client-refused.log" | grep -q '^refused: .*content packs differ' \
    || { echo "FAIL: the client was not told why it was refused:" >&2; cat "$run_dir/client-refused.log" >&2; exit 1; }
stop_server 1 0 1 0
grep -q '^declined by reason: .* structural 1 ' "$server_log" \
    || { echo "FAIL: the server did not count the structural decline:" >&2; cat "$server_log" >&2; exit 1; }
tr -d '\r' < "$run_dir/client-refused.log" | grep -q '^server: build .*, packs .*skelly.skewed' \
    || { echo "FAIL: the client did not say which server refused it:" >&2; exit 1; }
echo "ok: refused join"

# Two clients end abruptly mid-visit, then a third visits cleanly: the server must count the two
# sessions lost, not fail, and still serve. Its content notices a silent session in seconds, not
# the shipped content's, so that the suite does not wait for it.
crash_log=$run_dir/crash.log
start_server abrupt 3 scripts/test-content

# The crash must end the process abnormally and leave a record.
set +e
# shellcheck disable=SC2086
timeout 60 $runner "$client" --crash-log "$crash_log" --crash-test "$server_addr" > /dev/null 2>&1
status=$?
set -e
[ "$status" -ne 0 ] || { echo "FAIL: the crash test exited cleanly" >&2; exit 1; }
grep -q 'mork-client FATAL' "$crash_log" || { echo "FAIL: no crash record in $crash_log" >&2; exit 1; }
echo "ok: crash log"

# A client that never says goodbye and never gets to write a report.
killed_log=$run_dir/client-killed.log
# shellcheck disable=SC2086
timeout 60 $runner "$client" --ticks 1000000 "$server_addr" > "$killed_log" 2>&1 &
killed_pid=$!
for _ in $(seq 100); do
    tr -d '\r' < "$killed_log" | grep -q '^joined' && break
    sleep 0.1
done
tr -d '\r' < "$killed_log" | grep -q '^joined' || { echo "FAIL: the doomed client never joined" >&2; exit 1; }
# The pid is timeout's, so the signal goes to the client it runs.
pkill -KILL -P "$killed_pid"
wait "$killed_pid" 2> /dev/null || true
killed_pid=""

run_client survivor --ticks 10
stop_server 3 1 0 2
echo "ok: abrupt ends"
