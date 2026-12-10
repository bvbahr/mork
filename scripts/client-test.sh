#!/usr/bin/env bash
# Drives the headless C client against a real server: `client-test.sh [linux|asan|windows]`.
# First, a client whose header carries another digest than its core's, which must stop before the
# core writes anything. On Linux, env.sh's player_join, which must not take a join an earlier run
# left in its log for its player's. Then the scenarios, each for a player whose folder is named in more than
# ASCII: a clean visit, a visit over a slow and lossy link, on Windows one whose APPDATA is named so,
# a join the server declines, a full server, a server whose key changed, which the client refuses, a player whose
# key others may read, who is told how to mend it (not on Windows), and two abrupt ends that the
# server must count as lost sessions and survive, by serving one more visit: a deliberate crash,
# which must also leave a crash log, and a SIGKILL. Windows runs under wine, which is opt-in
# (MORK_WINE=1 for the suite).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
variant=${1:-linux}
run_dir=$run_dir/client-$variant
rm -rf "$run_dir"
mkdir -p "$run_dir"
cd "$here"

runner=$(variant_runner "$variant")
client=$(client_binary "$variant")
server=$(server_binary "$variant")
# Every server unless a scenario says otherwise, and every client a scenario starts itself, runs on
# the base set.
base=$(content_dir base)
# A visit ends once the client holds all its view distance, and the base set's view distance takes
# longer to fill than these scenarios, which are about how a session starts and ends, have: they
# see a short one.
short_view_distance=$(content_dir short-view-distance)

# A scenario that fails must not leave its server, the full server's that ends after the others
# (below), or the client it is to kill, behind.
server_pid=""
full_pid=""
killed_pid=""
trap '[ -z "$server_pid" ] || kill "$server_pid" 2> /dev/null || true
      [ -z "$full_pid" ] || kill "$full_pid" 2> /dev/null || true
      [ -z "$killed_pid" ] || kill "$killed_pid" 2> /dev/null || true' EXIT

# Each client plays a player of its own, who trusts each new server it meets: a second session of
# one player would take over the first, not stand beside it. Their folders are named in more than
# ASCII, given on the command line: the client takes its arguments as UTF-8, as the core takes every
# path, and every visit keeps its player's files where it was told to.
player() { echo "$run_dir/spieler-äö-日本/$1-player"; }

# logged_key <log>: the key the server logging to <log> said it holds, in the one text form the
# client shows a key in too.
logged_key() { tr -d '\r' < "$1" | sed -n 's/^key //p'; }
# Its checks of a log read the file itself, not tr's output (pipefail would fail a check whose grep
# found its line and closed the pipe early): a wine client's carriage returns end its lines, after
# what each pattern matches.

# start_server <name> [sessions [content folder [address [guard]]]]: serves that many sessions (one by
# default), then exits, on the base set unless a folder says otherwise, on a free local port
# unless an address says otherwise, and is ended once the guard's seconds (60 unless given) have
# passed, so a hung run cannot hold the machine. Each name is a server with a key of its own. Sets
# server_pid, server_log and server_addr.
start_server() {
    server_log=$run_dir/server-$1.log
    log_fresh "$server_log"
    server_key=$(server_data "$server_log")
    # shellcheck disable=SC2086 # the runner is a command line or empty
    timeout "${5:-60}" $runner "$server" --listen "${4:-127.0.0.1:0}" --sessions "${2:-1}" --content "${3:-$base}" \
        --data "$server_key" > "$server_log" 2>&1 &
    server_pid=$!
    server_addr=$(server_log_address "$server_log") && return 0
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
    timeout 60 $runner "$client" --content "$short_view_distance" --player "$(player "$name")" "$@" "$server_addr" \
        > "$run_dir/client-$name.log" 2>&1 \
        || { echo "FAIL: client $name:" >&2; cat "$run_dir/client-$name.log" >&2; return 1; }
    grep -q '^visit-result OK' "$run_dir/client-$name.log" \
        || { echo "FAIL: client $name did not report OK" >&2; return 1; }
}

# visit <name> [client flags]: one visit to a fresh server.
visit() {
    start_server "$1"
    run_client "$@"
    stop_server 1 1 0 0
    echo "ok: $1"
}

# A client whose header carries a digest other than its core's stops at its first call, before the
# core writes anything laid out by either header. The content folder does not exist, so a client
# that went on to load its settings, the first call that has the core write a struct, would say so:
# nothing but the mismatch may be said. Valid content would let a check placed after the settings
# pass. No server is needed: it must not get as far as asking one.
mismatch_log=$run_dir/client-other-digest.log
set +e
# shellcheck disable=SC2086
timeout 60 $runner "$(other_digest_client_binary "$variant")" --content "$run_dir/no-content" \
    --player "$(player other-digest)" --ticks 10 127.0.0.1:9 > "$mismatch_log" 2>&1
status=$?
set -e
[ "$status" -eq 1 ] || { echo "FAIL: a client with another digest ended with status $status, not 1:" >&2; cat "$mismatch_log" >&2; exit 1; }
said=$(tr -d '\r' < "$mismatch_log")
[ "$said" = "the core's header carries a different digest from this program's (result 8)" ] \
    || { echo "FAIL: a client with another digest did more than say so:" >&2; cat "$mismatch_log" >&2; exit 1; }
echo "ok: another digest stops the client first"

# player_join (env.sh) returns once its player has joined, not on a `joined:` line an earlier run
# left in the log: the log holds a join, and the player, a stand-in for the client, starts late, after
# player_join's first looks at the log, as its path is found then, which the background command
# expands before it opens the log.
# Run once, on Linux, as player_join starts the Linux client.
if [ "$variant" = linux ]; then
    stale_log=$run_dir/client-stale.log
    late_player=$run_dir/late-player
    printf '%s\n' '#!/bin/sh' 'echo "joined: late"' 'exec sleep 30' > "$late_player"
    chmod +x "$late_player"
    echo "joined: stale" > "$stale_log"
    # A subshell, so that its stand-in client and its address stay its own, and its player is
    # stopped as it exits.
    # shellcheck disable=SC2329,SC2034 # player_join calls client_binary and reads address
    (
        client_binary() { sleep 0.3; echo "$late_player"; }
        address=127.0.0.1:9
        player_join "$stale_log" 60 "$base"
        [ "$(cat "$stale_log")" = "joined: late" ] \
            || { echo "FAIL: player_join returned before its player joined:" >&2; cat "$stale_log" >&2; exit 1; }
    )
    echo "ok: a stale join is not a join"
fi

visit clean --ticks 10
[ -s "$(player clean)/player.key" ] || { echo "FAIL: no key in $(player clean)" >&2; exit 1; }
# The clean visit's player trusted that server: the changed-key scenario below comes back to its address.
trusted_addr=$server_addr
trusted_key=$(logged_key "$server_log")
[ -n "$trusted_key" ] || { echo "FAIL: the clean visit's server did not log its key" >&2; exit 1; }
visit conditioned --ticks 10 --latency-ms 20 --loss-permille 200 --seed 7
# A hand chosen for a slot the joined world's kit lacks, as a key bound past it or a choice made before
# the join would be, is dropped once the player is in the world, and the visit goes on. Slot 8 is the
# last any kit may have (MORK_MAX_KIT_SLOTS), past the base set's kit.
visit hand-past-the-kit --ticks 10 --hand 8
grep -q "^walk: slot 8 is past this world's kit of [0-9]* slots: the hand stays" \
    "$run_dir/client-hand-past-the-kit.log" \
    || { echo "FAIL: the client did not drop a hand past the kit:" >&2; cat "$run_dir/client-hand-past-the-kit.log" >&2; exit 1; }

# With no --player, a Windows client asks the core for its player's folder, which is under APPDATA
# (mork_core_player_folder), and which a user name outside the code page leaves unreadable to the
# ANSI calls. Wine sets APPDATA itself, so cmd sets it again for the client it starts. Wine reads
# the command line in the locale's encoding, which is pinned to UTF-8 so the name arrives whole
# whatever the host's is.
if [ "$variant" = windows ]; then
    appdata=$run_dir/benutzer-äö-日本
    mkdir -p "$appdata"
    start_server appdata
    # shellcheck disable=SC2086 # the runner is a command line
    timeout 60 env LC_ALL=C.UTF-8 $wine_runner cmd /c \
        "set APPDATA=$(wine_path "$appdata")&& $(wine_path "$client") --content $(wine_path "$short_view_distance") --ticks 10 $server_addr" \
        > "$run_dir/client-appdata.log" 2>&1 \
        || { echo "FAIL: client appdata:" >&2; cat "$run_dir/client-appdata.log" >&2; exit 1; }
    grep -q '^visit-result OK' "$run_dir/client-appdata.log" \
        || { echo "FAIL: client appdata did not report OK:" >&2; cat "$run_dir/client-appdata.log" >&2; exit 1; }
    stop_server 1 1 0 0
    [ -s "$appdata/mork/player.key" ] || { echo "FAIL: no key under the APPDATA $appdata" >&2; exit 1; }
    echo "ok: APPDATA named in more than ASCII"
fi

# A server of other content than the client's own is joined all the same: the client fetches the
# server's shared content once, holds it, and plays on it; a second visit finds it in the client's
# cache under that server's key and fetches nothing. This client loads no asset folder, so the
# asset pack the content names that the client lacks is no reason to decline (cache task 5). Its
# own content is the short view distance's, as the session scenarios', so a visit waits for few
# chunks: the view distance is the client's own, not the server's.
start_server fetched 2 "$(content_dir skewed)"
for visit in first second; do
    # shellcheck disable=SC2086
    timeout 60 $runner "$client" --content "$short_view_distance" --player "$(player fetched)" --ticks 10 "$server_addr" \
        > "$run_dir/client-fetched-$visit.log" 2>&1 \
        || { echo "FAIL: the $visit visit to a server of other content:" >&2; cat "$run_dir/client-fetched-$visit.log" >&2; exit 1; }
    grep -q '^visit-result OK' "$run_dir/client-fetched-$visit.log" \
        || { echo "FAIL: the $visit visit did not report OK:" >&2; cat "$run_dir/client-fetched-$visit.log" >&2; exit 1; }
    grep -q '^server: build .*, content 0x[0-9a-f]\{16\}$' "$run_dir/client-fetched-$visit.log" \
        || { echo "FAIL: the client did not say which server it joined:" >&2; exit 1; }
    grep -q '^holding the server.s content 0x[0-9a-f]\{16\}$' "$run_dir/client-fetched-$visit.log" \
        || { echo "FAIL: the $visit visit did not hold the server's content:" >&2; cat "$run_dir/client-fetched-$visit.log" >&2; exit 1; }
done
stop_server 2 2 0 0
grep -q '^content: sent 1 ' "$server_log" \
    || { echo "FAIL: the server did not send its content once:" >&2; cat "$server_log" >&2; exit 1; }
echo "ok: a server of other content, fetched once"

# A full server declines a second player while the first plays, and both logs say which capacity
# was full, in the same words. The first then ends abruptly, as nothing else would end it. This
# server spans the scenarios after this one too, as it is stopped last, so its guard, longer than the
# others', spans them, and a slow runner (wine, asan on a loaded host) is not failed by the guard. On its
# free local port it can, rarely, take the one the trusted server freed, which the changed-key and
# exposed-key scenarios below use.
start_server full 2 "$(content_dir one-seat)" "" 180
seated_log=$run_dir/client-seated.log
# shellcheck disable=SC2086
timeout 60 $runner "$client" --content "$base" --player "$(player seated)" --ticks 1000000 "$server_addr" > "$seated_log" 2>&1 &
killed_pid=$!
for _ in $(seq 100); do
    grep -q '^joined' "$seated_log" && break
    sleep 0.1
done
grep -q '^joined' "$seated_log" || { echo "FAIL: the seated client never joined:" >&2; cat "$seated_log" >&2; exit 1; }
set +e
# shellcheck disable=SC2086
timeout 60 $runner "$client" --content "$base" --player "$(player unseated)" --ticks 10 "$server_addr" > "$run_dir/client-full.log" 2>&1
status=$?
set -e
pkill -KILL -P "$killed_pid"
wait "$killed_pid" 2> /dev/null || true
killed_pid=""
[ "$status" -eq 1 ] || { echo "FAIL: a join to a full server ended with status $status, not 1" >&2; exit 1; }
detail="every seat is taken: capacity.players is 1"
grep -qF "decline detail: $detail" "$run_dir/client-full.log" \
    || { echo "FAIL: the client did not log which capacity was full:" >&2; cat "$run_dir/client-full.log" >&2; exit 1; }
# The server ends once it counts the first's session lost, after the content's idle timeout: the
# scenarios below run while it waits, and it is stopped and its log read after them.
full_pid=$server_pid full_log=$server_log full_detail=$detail
server_pid=""

# Another server on the address of one the player trusted, with a key of its own: the client must
# refuse it before joining, and tell the player both keys, in the very text each server's log gives
# its own. Nothing asks them, so it ends at once.
start_server changed 1 "$base" "$trusted_addr"
set +e
# shellcheck disable=SC2086
timeout 60 $runner "$client" --content "$base" --player "$(player clean)" --ticks 10 "$server_addr" > "$run_dir/client-changed.log" 2>&1
status=$?
set -e
kill "$server_pid"
wait "$server_pid" 2> /dev/null || true
[ "$status" -eq 1 ] || { echo "FAIL: a changed key ended with status $status, not 1" >&2; exit 1; }
told="the server's key changed: it offers $(logged_key "$server_log"), the player trusted $trusted_key"
grep -qF "$told" "$run_dir/client-changed.log" \
    || { echo "FAIL: the client did not refuse the changed key with both servers' keys as they log them:" >&2; cat "$run_dir/client-changed.log" >&2; exit 1; }
! grep -q '^joined' "$run_dir/client-changed.log" \
    || { echo "FAIL: the client joined a server whose key changed" >&2; exit 1; }
echo "ok: changed key refused"

# A player whose key others may read is told which file it is and how to make it theirs alone, and
# joins nothing. Windows keeps no Unix modes: a key there has its folder's permissions.
if [ "$variant" != windows ]; then
    exposed=$(player exposed)
    mkdir -p "$exposed"
    cp "$(player clean)/player.key" "$exposed/player.key"
    chmod 644 "$exposed/player.key"
    set +e
    timeout 60 "$client" --content "$base" --player "$exposed" --ticks 10 "$trusted_addr" > "$run_dir/client-exposed.log" 2>&1
    status=$?
    set -e
    [ "$status" -ne 0 ] || { echo "FAIL: a client with an exposed key ended well" >&2; exit 1; }
    grep -qF "the player's key cannot be used: the key file $exposed/player.key may be read by others than its owner; make it the owner's alone (chmod 600 $exposed/player.key)" \
        "$run_dir/client-exposed.log" \
        || { echo "FAIL: the player was not told how to mend an exposed key:" >&2; cat "$run_dir/client-exposed.log" >&2; exit 1; }
    echo "ok: exposed key named"
fi

# Two clients end abruptly mid-visit, then a third visits cleanly: the server must count the two
# sessions lost, not fail, and still serve. Its content notices a silent session in seconds, not
# the base set's, so that the suite does not wait for it.
crash_log=$run_dir/crash.log
start_server abrupt 3 "$(content_dir scenario)"

# The crash must end the process abnormally and leave a record.
set +e
# shellcheck disable=SC2086
timeout 60 $runner "$client" --content "$base" --player "$(player crash)" --crash-log "$crash_log" --crash-test "$server_addr" > /dev/null 2>&1
status=$?
set -e
[ "$status" -ne 0 ] || { echo "FAIL: the crash test exited cleanly" >&2; exit 1; }
grep -q 'mork-client FATAL' "$crash_log" || { echo "FAIL: no crash record in $crash_log" >&2; exit 1; }
echo "ok: crash log"

# A client that never says goodbye and never gets to write a report.
killed_log=$run_dir/client-killed.log
# shellcheck disable=SC2086
timeout 60 $runner "$client" --content "$base" --player "$(player killed)" --ticks 1000000 "$server_addr" > "$killed_log" 2>&1 &
killed_pid=$!
for _ in $(seq 100); do
    grep -q '^joined' "$killed_log" && break
    sleep 0.1
done
grep -q '^joined' "$killed_log" || { echo "FAIL: the doomed client never joined" >&2; exit 1; }
# The pid is timeout's, so the signal goes to the client it runs.
pkill -KILL -P "$killed_pid"
wait "$killed_pid" 2> /dev/null || true
killed_pid=""

run_client survivor --ticks 10
stop_server 3 1 0 2
echo "ok: abrupt ends"

# The full server, which counted its first player's session lost while the scenarios above ran.
server_pid=$full_pid server_log=$full_log
full_pid=""
stop_server 2 0 1 1
grep -qF "declined by the server for server_full: $full_detail" "$server_log" \
    || { echo "FAIL: the server did not log which capacity was full:" >&2; cat "$server_log" >&2; exit 1; }
echo "ok: full server"
