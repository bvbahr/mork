#!/bin/sh
# Runs a client against two fresh servers and fails on any mismatch:
# `compare.sh <client variant> <server variant>` with variants linux, asan or windows.
# The client connects to server A, checks the digest stream and disconnects, then rejoins server
# B, which announces different capacities. Windows binaries run under wine. The worldgen
# digests of client and server must agree, and with the Linux client's when it is not Linux.
set -eu
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/servers.sh"
client_variant=${1:-linux}
server_variant=${2:-$client_variant}

case "$client_variant" in
    windows) client=$out/windows/client.exe ;;
    *) client=$out/$client_variant/client ;;
esac

start_server "$server_variant" a 4 16
start_server "$server_variant" b 16 128

client_log=$run_dir/client-$client_variant-vs-$server_variant.log
status=0
# shellcheck disable=SC2046 # the runner is a command or empty
timeout 60 $(runner_for "$client_variant") "$client" "$a_addr" "$b_addr" > "$client_log" 2>&1 || status=$?
cat "$client_log"
wait_server a
wait_server b
[ "$status" -eq 0 ] || { echo "FAIL: client exited with $status" >&2; exit 1; }
grep -q 'flow-result OK' "$client_log" || { echo "FAIL: no flow-result OK" >&2; exit 1; }

client_digest=$(digest_of < "$client_log")
server_digest=$(digest_of < "$run_dir/server-a.log")
echo "worldgen digest: client $client_variant $client_digest, server $server_variant $server_digest"
[ -n "$client_digest" ] && [ "$client_digest" = "$server_digest" ] \
    || { echo "FAIL: client and server worldgen digests differ" >&2; exit 1; }

if [ "$client_variant" = windows ]; then
    # A server told to serve no sessions prints its digest and exits.
    linux_digest=$("$cargo_dir/release/mork-server" --sessions 0 | digest_of)
    [ "$client_digest" = "$linux_digest" ] || { echo "FAIL: windows and linux digests differ" >&2; exit 1; }
    echo "worldgen digest matches the Linux client's"
fi
echo "OK: $client_variant client <-> $server_variant servers"
