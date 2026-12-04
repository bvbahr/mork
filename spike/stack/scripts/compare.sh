#!/bin/sh
# Runs a variant's client and server and fails unless their worldgen digests agree:
# `compare.sh [linux|asan|windows]`. The windows variant runs under wine and must also match
# the Linux client, the cross-platform bit-exactness check.
set -eu
. "$(dirname "$0")/env.sh"
variant=${1:-linux}

# The Windows C runtime's stdout writes CRLF; Rust's does not.
digest_of() { tr -d '\r' | grep '^worldgen-digest ' | awk '{print $2}'; }

case "$variant" in
    linux)   client=$out/linux/client;      server=$cargo_dir/release/mork-server; runner="" ;;
    asan)    client=$out/asan/client;       server=$cargo_dir/release/mork-server; runner="" ;;
    windows) client=$out/windows/client.exe
             server=$cargo_dir/x86_64-pc-windows-gnu/release/mork-server.exe
             runner=wine ;;
    *) echo "compare: unknown variant '$variant'" >&2; exit 2 ;;
esac

# shellcheck disable=SC2086 # runner is a command or empty
client_output=$($runner "$client")
echo "$client_output"
client_digest=$(echo "$client_output" | digest_of)
# shellcheck disable=SC2086
server_digest=$($runner "$server" | digest_of)
echo "client $variant: $client_digest"
echo "server $variant: $server_digest"
[ -n "$client_digest" ] && [ "$client_digest" = "$server_digest" ] \
    || { echo "FAIL: client and server digests differ" >&2; exit 1; }

if [ "$variant" = windows ]; then
    linux_digest=$("$out/linux/client" | digest_of)
    echo "client linux:   $linux_digest"
    [ "$client_digest" = "$linux_digest" ] \
        || { echo "FAIL: windows and linux digests differ" >&2; exit 1; }
fi
echo "OK: digests agree"
