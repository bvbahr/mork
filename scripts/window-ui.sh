#!/usr/bin/env bash
# The windowed client's UI, on joins that end before the world and, for the devtools, in it, under
# a virtual X server: `window-ui.sh`. The client presses the base UI mod's buttons as a player
# would, through the UI's input, and shoots each screen it presses one on into the run's
# window-ui-shots folder.
# - A server whose asset packs differ declines the join: the screen must say why in the words of
#   the client's content and offer retry and quit. Retry must join again, to be declined again, and
#   quit must end the client.
# - A server new to the player: the screen must ask whether to trust its key. Leaving must join
#   nothing and offer to try again, which must ask again; trusting must join.
# - Another server on that address, with a key of its own: the client must refuse it unasked, and
#   the screen must say so and offer retry and quit. Through the known server, the player must be
#   able to forget the key they trusted there, after which the next join asks them afresh; a key
#   that cannot be forgotten must lead to the file to mend.
# - The player's known servers file, damaged: the screen must name it and offer retry and quit.
# - The player's key, readable by others: the game must not start, must say why and offer to quit,
#   and must end with status 1 once the player quits.
# - A cache folder that cannot be written, a file where it should be: the same, its log naming the
#   folder and the system's error, its screen shot into window-ui-shots/cache-unusable.
# - The devtools panel, pressed by keys alone as the player plays: it must open and close on the
#   devtools key and switch flight on and off where the server grants it, in the visit that trusted
#   the new server, its shots beside the trust screens'; and on a server that grants it to nobody
#   say so, keep it off and close on Escape, in the visit that trusted the changed key afresh, its
#   shots into window-ui-shots/forget.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
mkdir -p "$run_dir"
cd "$here"
shots=$run_dir/window-ui-shots
rm -rf -- "$shots"
mkdir -p "$shots"
# The software renderer draws the base set's view distance a few frames a second, so the visits
# that enter the world use the short view distance (same shared content, UI and devtools).
short_view_distance=$(content_dir short-view-distance)

server_pid=""
worlds=$(server_data "$run_dir/window-ui.log")
trap '[ -z "$server_pid" ] || kill "$server_pid" 2> /dev/null || true
      rm -rf -- "$worlds"' EXIT

# serve <name> <sessions> <address> [content set]: starts a server with a key of its own on
# <address>, on the base set unless a set says otherwise, logging to server_log. Sets
# server_pid and address.
serve() {
    server_log=$run_dir/window-ui-$1-server.log
    log_fresh "$server_log"
    sessions=$2 listen=$3 data=$worlds/$1 content=$(content_dir "${4:-base}")
    timeout 60 "$(server_binary linux)" --listen "$listen" --sessions "$sessions" --data "$data" \
        --content "$content" > "$server_log" 2>&1 &
    server_pid=$!
    address=$(server_log_address "$server_log") || { echo "the server did not start:" >&2; cat "$server_log" >&2; exit 1; }
}

# ended <sessions line>: fails unless the server ended without failing, having counted its sessions so.
ended() {
    wait "$server_pid" || { echo "FAIL: the server failed:" >&2; cat "$server_log" >&2; exit 1; }
    server_pid=""
    grep -q "^sessions: $1" "$server_log" \
        || { echo "FAIL: the server did not count sessions: $1:" >&2; cat "$server_log" >&2; exit 1; }
}

fail() {
    echo "FAIL: $1:" >&2
    cat "$log" >&2
    exit 1
}

# client_ending <status> <name> <client arguments...>: one windowed client, which must end with
# <status>. Sets log.
client_ending() {
    wanted=$1
    log=$run_dir/window-ui-$2-client.log
    shift 2
    status=0
    MORK_DISPLAY="" window_client "$log" 60 --ui-shots "$shots" "$@" "$address" || status=$?
    [ "$status" -eq "$wanted" ] || fail "the client ended with status $status, not $wanted"
}

# client <name> <client arguments...>: one windowed client, which must end well. Sets log.
client() {
    client_ending 0 "$@"
}

# The server's content wants an asset pack the client's asset folder lacks, so the client declines
# the join at its content stage, each time, for asset_pack_missing.
serve declined 2 127.0.0.1:0 skewed
client declined --ticks 10 --ui-clicks trust,retry,quit
[ "$(grep -c '^declined: .*art your game lacks' "$log")" -eq 2 ] || fail "the client did not decline twice"
grep -q "^the server's content cannot be held here: .*skelly.skewed" "$log" \
    || fail "the client's log does not name the pack it lacks"
grep -q '^ui: clicked retry' "$log" || fail "retry was not clicked"
grep -q '^retrying the join' "$log" || fail "retry did not join again"
grep -q '^ui: the player quit' "$log" || fail "quit did not end the client"
ended 'started 2 clean 0 declined 2 lost 0'
echo "ok: window UI declined, retried and quit"

# The player trusts a new server; once in the world, that visit opens the devtools panel by the
# keyboard alone: the devtools key opens it, F (flight's key) switches flight on and again off, and
# the devtools key closes it; the server grants each mode in turn. Each key's shot is named for its
# step, as all share the stage, and shows the screen the key is pressed on.
serve trusted 1 127.0.0.1:0
client trusted --ticks 10 --content "$short_view_distance" \
    --ui-clicks leave,retry,trust,key:devtools,key:F,key:F,key:devtools \
    --shot "$run_dir/window-ui-trusted.png"
trusting_player=$(player_folder "$log")
grep -q "^not trusting the server's key" "$log" || fail "leaving did not refuse the key"
[ "$(grep -c "^the server's key is new to this player" "$log")" -eq 2 ] || fail "the player was not asked again"
grep -q "^trusting the server's key" "$log" || fail "trusting did not take the key"
grep -q '^joined' "$log" || fail "the client did not join once it trusted the server"
grep -q '^ui: devtools panel opened' "$log" || fail "the devtools key did not open the panel"
modes=$({ grep -E '^(devtools: flight asks for|movement:) mode' "$log" || true; } | tr '\n' ';')
[ "$modes" = 'devtools: flight asks for mode fly;movement: mode fly;devtools: flight asks for mode walk;movement: mode walk;' ] \
    || fail "flight's key on the open panel did not switch flight on and off, each granted: $modes"
grep -q '^ui: devtools panel closed' "$log" || fail "the devtools key did not close the panel"
# The refusal costs the server nothing: the connection closes before a session would start.
ended 'started 1 clean 1 declined 0 lost 0'
for stage in trust untrusted; do
    [ -s "$shots/$stage.png" ] || fail "no shot of the $stage screen"
done
for shot in playing-5-F playing-6-F playing-7-devtools; do
    [ -s "$shots/$shot.png" ] || fail "no shot of the devtools panel at $shot"
done
echo "ok: window UI asked to trust, left, was asked again and trusted"
echo "ok: window UI's devtools panel opened, switched flight on and off and closed, by the keyboard alone"

# This server grants the devtools to nobody, for the visit that forgets the key and joins it below: the
# clients refused before then never reach its content.
serve changed 1 "$address" devtools-denied
# The later --player is the one the client takes: the player who trusted the last server.
client changed --ticks 10 --ui-clicks quit --player "$trusting_player"
grep -q "^the server's key changed: it offers" "$log" || fail "the client did not refuse the changed key"
grep -q '^ui: the player quit' "$log" || fail "quit did not end the client"
! grep -q '^joined' "$log" || fail "the client joined a server whose key changed"
[ -s "$shots/changed.png" ] || fail "no shot of the changed screen"
grep -qF "$trusting_player/known_servers" "$log" || fail "the client did not say where the trusted key is kept"
echo "ok: window UI refused a changed key"

# A key the player cannot forget, as their folder takes no new file: the known servers file is
# readable, so the server is judged and refused, but it cannot be written, and the screen must say
# so and name the file to mend, never stand still at the button. Each scenario's shots go to a
# folder of their own, so the changed screen's shot above stays the one of a plain refusal. Root
# writes whatever the modes say, so it has no folder to try this in.
if [ "$(id -u)" -ne 0 ]; then
    unforgotten_shots=$shots/unforgotten
    mkdir -p "$unforgotten_shots"
    chmod a-w "$trusting_player"
    status=0
    (client unforgotten --ticks 10 --ui-clicks known-server,forget,quit --ui-shots "$unforgotten_shots" \
        --player "$trusting_player") || status=$?
    chmod u+w "$trusting_player"
    [ "$status" -eq 0 ] || exit "$status"
    log=$run_dir/window-ui-unforgotten-client.log
    grep -qF "could not forget the key trusted at $address: $trusting_player/known_servers could not be read or written" \
        "$log" || fail "the client did not say the key could not be forgotten"
    ! grep -q "^forgot the key" "$log" || fail "the client forgot a key it could not write away"
    for stage in changed known-server known-servers-unusable; do
        [ -s "$unforgotten_shots/$stage.png" ] || fail "no shot of the $stage screen"
    done
    echo "ok: window UI named the file when a key could not be forgotten"
fi

# The player turns to the known server, goes back, turns to it again and forgets the key they
# trusted: the next join asks them afresh, and trusting joins. In the world, on this server that
# grants flight to nobody, the devtools panel says so, its flight cannot be switched on, and Escape
# closes it.
forget_shots=$shots/forget
mkdir -p "$forget_shots"
client forget --ticks 10 --content "$short_view_distance" \
    --ui-clicks known-server,back,known-server,forget,retry,trust,key:devtools,key:F,key:escape \
    --ui-shots "$forget_shots" --shot "$run_dir/window-ui-forget.png" --player "$trusting_player"
grep -q "^the server's key changed: it offers" "$log" || fail "the forget client did not meet the changed key"
grep -q "^forgot the key trusted at $address" "$log" || fail "the key was not forgotten"
grep -q "^the server's key is new to this player" "$log" || fail "the next join did not ask afresh"
grep -q "^trusting the server's key" "$log" || fail "trusting after forgetting did not take the key"
grep -q '^joined' "$log" || fail "the client did not join once it trusted the server's new key"
grep -q '^ui: devtools panel opened' "$log" || fail "the devtools key did not open the panel"
! grep -q '^devtools: ' "$log" || fail "a denied tool asked for its mode"
! grep -q '^movement: mode fly' "$log" || fail "the player flew on a server that grants flight to nobody"
grep -q '^ui: devtools panel closed' "$log" || fail "Escape did not close the panel"
ended 'started 1 clean 1 declined 0 lost 0'
for stage in changed known-server forgotten trust; do
    [ -s "$forget_shots/$stage.png" ] || fail "no shot of the $stage screen"
done
for shot in playing-8-F playing-9-escape; do
    [ -s "$forget_shots/$shot.png" ] || fail "no shot of the denied devtools panel at $shot"
done
echo "ok: window UI forgot a changed key, was asked afresh and trusted"
echo "ok: window UI's devtools panel said flight is not granted, kept it off and closed on Escape"

# The same player's known servers file, damaged: no server can be judged, and the screen must name
# the file to mend.
serve known-servers-unusable 1 "$address"
echo "$address not a key" > "$trusting_player/known_servers"
client known-servers-unusable --ticks 10 --ui-clicks quit --player "$trusting_player"
grep -qF "the servers this player trusts could not be read or written: $trusting_player/known_servers" "$log" \
    || fail "the client did not name the damaged file"
! grep -q '^joined' "$log" || fail "the client joined a server it could not judge"
[ -s "$shots/known-servers-unusable.png" ] || fail "no shot of the unusable known servers screen"
kill "$server_pid"
wait "$server_pid" 2> /dev/null || true
server_pid=""
echo "ok: window UI named a damaged known servers file"

# The same player's key, which others may now read: the game does not start. Its log gives the
# core's words, and its screen the content's, and offers to quit, which ends the client as the
# failure it is; what the screen holds, ui-test checks. No server is asked.
chmod 644 "$trusting_player/player.key"
client_ending 1 key-unusable --ui-clicks quit --player "$trusting_player"
grep -qF "the player's key cannot be used: the key file $trusting_player/player.key may be read by others" "$log" \
    || fail "the client did not say why the key cannot be used"
grep -q '^ui: the player quit' "$log" || fail "quit did not end the client"
[ -s "$shots/not-started.png" ] || fail "no shot of the not-started screen"
echo "ok: window UI did not start on a key others may read, said why and quit with status 1"

# A cache folder that is a file: the core starts, its seed cannot place the content, and the game
# does not start, as for the key; the later --cache and --ui-shots are the ones the client takes.
cache_file=$run_dir/window-ui-cache-file
printf 'not a folder\n' > "$cache_file"
mkdir -p "$shots/cache-unusable"
client_ending 1 cache-unusable --ui-clicks quit --cache "$cache_file" --ui-shots "$shots/cache-unusable"
said=$(grep -E "^the content cache in $cache_file cannot be written: $cache_file/content/.*\(os error [0-9]+\)" "$log") \
    || fail "the client did not name the cache folder and the system's error"
echo "said: $said"
grep -q '^ui: the player quit' "$log" || fail "quit did not end the client"
[ -s "$shots/cache-unusable/not-started.png" ] || fail "no shot of the not-started screen"
echo "ok: window UI did not start on a cache folder that cannot be written, said where and why and quit with status 1"
