#!/usr/bin/env bash
# First-person evidence, not a gameplay or budget scenario: the windowed client plays content/sets/first-person.jsonnet's
# one player as a script, seen from its eyes (--eyes), and shoots the world from them while its session holds:
# looking ahead, down at its legs, as far down as play lets it, jumping, walking, running, breaking and placing.
# Each shot is a visit of its own, to a server of its own, so that each player stands where the set spawns it. The own
# doll is drawn from its eyes, its head collapsed and its posed eye under the camera, and its strikes start at the
# click (task/first-person).
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"

mkdir -p "$run_dir"
cd "$here"
guard=180
content=$(content_dir first-person)
shots=$run_dir/first-person
mkdir -p "$shots"

# first_person <name> <ticks> [client arguments...]: one visit seen from the player's eyes, which listens to <ticks>
# server ticks from when it is in the world and then shoots them as <name>.png.
first_person() {
    first_person_name=$1 first_person_ticks=$2
    shift 2
    server_start "$run_dir/first-person-$first_person_name-server.log" "$guard" first-person
    first_person_log=$run_dir/first-person-$first_person_name.log
    window_client "$first_person_log" "$guard" --ui-clicks trust --content "$content" \
        --ticks "$first_person_ticks" --shot "$run_dir/first-person-$first_person_name-window.png" \
        --eyes "$shots/$first_person_name.png" "$@" "$address" \
        || { echo "the client failed for $first_person_name:" >&2; cat "$first_person_log" >&2; exit 1; }
    grep -q '^shot: eyes, .*, session held$' "$first_person_log" \
        || { echo "the client shot $first_person_name not from its eyes while its session held" >&2; exit 1; }
    kill "$server_pid" 2> /dev/null || true
    wait "$server_pid" 2> /dev/null || true
}

first_person ahead 60 --pitch 0
first_person down 60 --pitch -0.2
# Standing, looking as far down as play lets a player (walk.h's WALK_PITCH_LIMIT_TURNS, 0.24 turns, 86 degrees).
first_person steepest 60 --pitch -0.24
# Jumping where it stands, looking down at its legs: a held jump jumps again as it lands, so the shot finds it in the
# air.
first_person airborne 50 --pitch -0.2 --hold jump
# Looking down far enough to see the legs step.
first_person walking 50 --pitch -0.22 --hold forward --pace 0.3
# Running at play's pace, looking down as the shot of the legs does; it turns as it goes, round a circle of 2.27 m
# (walkers.jsonnet's run), so that it stays on the level ground it stands on.
first_person running 50 --pitch -0.2 --hold forward,turn-left
# A build every few ticks, at the ground ahead, which a builder looks down at; the client shoots a strike's arm's
# way into one. The placer breaks now and then too, so that the blocks it stacks stay within its reach.
first_person digging 60 --break-every 7
first_person placing 60 --place-every 7 --break-every 10
for name in ahead down steepest airborne walking running digging placing; do
    echo "$name: $(grep '^shot: eyes, ' "$run_dir/first-person-$name.log")"
done
echo "first-person: shots in $shots"
