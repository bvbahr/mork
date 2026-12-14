#!/usr/bin/env bash
# Action evidence, not a gameplay or budget scenario: three headless players join in turn, so that they take the
# seats content/sets/action.content.ts frames; the outer two break and place at the ground ahead of them, the middle one
# stands by; a windowed client, the fourth player, flies the set's viewpoints and shoots their dolls striking, as the
# server tells it each player's last build.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"

display_needed action
mkdir -p "$run_dir"
cd "$here"
guard=180
content=$(content_dir action)
server_start "$run_dir/action-server.log" "$guard" action 4

# action_player <name> [client arguments...]: a headless player who has joined once this returns. It asks for more
# ticks than the shots take, and is stopped when the script exits.
action_players=""
action_player() {
    action_player_name=$1
    shift
    player_join "$run_dir/action-$action_player_name.log" "$guard" "$content" --ticks 4500 "$@"
    action_players="$action_players $player_pid"
}
# Server ticks between the breaks and the placings: a build every few ticks, at differing beats.
action_player breaker --break-every 7 --place-every 11
action_player bystander --pitch 0
action_player placer --place-every 7 --break-every 10

frames_shoot action "$guard" --content "$content" --ticks 300 "$address" \
    || { echo "the watching client failed:" >&2; cat "$frames_client_log" >&2; exit 1; }
harness frames held "$frames_client_log"
grep '^shot: viewpoint ' "$frames_client_log"
# The players stayed to the last shot.
for pid in $action_players; do
    kill -0 "$pid" 2> /dev/null || { echo "a player left before the shots were taken" >&2; exit 1; }
done
echo "action: shots in $frames_viewpoints"
