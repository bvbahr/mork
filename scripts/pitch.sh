#!/bin/sh
# Pitch evidence, not a gameplay or budget scenario: three headless players join in turn, so that they take the
# seats content/sets/pitch.jsonnet frames, and look up, level and down; a windowed client, the fourth player,
# flies the set's viewpoints and shoots their dolls bending to the pitch the server carries.
set -eu
. "$(dirname "$0")/env.sh"

[ -f "$assets_dir/.unpacked" ] || { echo "pitch: no unpacked assets in $assets_dir; mise run test unpacks them" >&2; exit 1; }
mkdir -p "$run_dir"
cd "$here"
guard=180
content=$(content_dir pitch)
server_start "$run_dir/pitch-server.log" "$guard" 4 pitch

# The looking players are ended once the shots are taken, and with the script if it fails.
lookers=""
trap 'kill "$server_pid" $lookers 2> /dev/null || true' EXIT

# look <name> <turns>: a headless player looking <turns> above level, who has joined once this returns.
look() {
    look_log=$run_dir/pitch-$1.log
    look_player=$(player_folder "$look_log")
    rm -rf -- "$look_player"
    timeout "$guard" "$(client_binary linux)" --content "$content" --player "$look_player" --ticks 4500 \
        --pitch "$2" "$address" > "$look_log" 2>&1 &
    lookers="$lookers $!"
    for _ in $(seq 200); do
        ! grep -q '^joined: ' "$look_log" || return 0
        sleep 0.1
    done
    echo "player $1 did not join:" >&2
    cat "$look_log" >&2
    exit 1
}
look up 0.2
look level 0
look down -0.2

shots=$run_dir/pitch-viewpoints
rm -rf -- "$shots"
mkdir -p "$shots"
watcher_log=$run_dir/pitch-watcher.log
window_client "$watcher_log" "$guard" --content "$content" --ui-clicks trust --ticks 300 \
    --shot "$run_dir/pitch.png" --viewpoint-shots "$shots" "$address" \
    || { echo "the watcher failed:" >&2; cat "$watcher_log" >&2; exit 1; }
grep '^shot: viewpoint ' "$watcher_log"
for viewpoint in right front; do
    [ -s "$shots/$viewpoint.png" ] || { echo "no shot of viewpoint $viewpoint" >&2; exit 1; }
    grep -q "^shot: viewpoint $viewpoint, .*session held" "$watcher_log" \
        || { echo "viewpoint $viewpoint was not shot in the session" >&2; exit 1; }
done
# The looking players held their looks to the last shot.
for pid in $lookers; do
    kill -0 "$pid" 2> /dev/null || { echo "a looking player left before the shots were taken" >&2; exit 1; }
done
echo "pitch: shots in $shots"
