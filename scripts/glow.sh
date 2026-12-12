#!/usr/bin/env bash
# Carried light evidence (slice/night, task 3), not a measurement: `glow.sh <set>` has a headless player join
# first and stand by night with the glowstick in its hand or nothing, on doll-grounded's pad (glow, glow-unlit) or
# in a hollow under rock (glow-cave, glow-cave-unlit; by day, in fog, glow-cave-day), or with a dimmer glowstick
# it takes into its hand from its kit's second slot (glow-hand, slice/night task 4), or with the flashlight
# there (glow-beam, task/beam; glow-beam-own in the windowed client's own hand, glow-beam-coarse over terrain
# meshed coarser, glow-beam-own-coarse using the same coarse set with the client's own flashlight); and the
# windowed client shoot it from a few metres off, into <set>-viewpoints in the run folder.
# bundle-run.sh's runs of the same names. Each is a check run: every shot is judged by the never-darker check
# (frames.sh's frames_check), with the glowstick and without.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"
case "${1:-}" in
    glow | glow-unlit | glow-cave | glow-cave-unlit | glow-cave-day | glow-hand | glow-beam | glow-beam-own | glow-beam-coarse | glow-beam-own-coarse) ;;
    *)
        echo "usage: glow.sh glow|glow-unlit|glow-cave|glow-cave-unlit|glow-cave-day|glow-hand|glow-beam|glow-beam-own|glow-beam-coarse|glow-beam-own-coarse" >&2
        exit 2
        ;;
esac
frames_check=1
# A player stands where it spawns, under the open sky: in the cave sets the watched player walks forward into
# a tunnel until the rock stops it (content/sets/glow-cave.content.ts).
case "$1" in
    glow-cave | glow-cave-unlit | glow-cave-day) frames_seats=("--hold forward --pace 0.3") ;;
    glow-hand) frames_seats=("--hand 1") ;;
    glow-beam | glow-beam-coarse) frames_seats=("--hand 1" "") ;;
    glow-beam-own | glow-beam-own-coarse) frames_seats=() ;;
    *) frames_seats=("") ;;
esac
# Every set's shots show the watched player, and those with a glowstick what it lights.
case "$1" in
    glow | glow-cave | glow-cave-day | glow-hand) frames_check_needs="carried actors" ;;
    glow-beam | glow-beam-own) frames_check_needs="beamed actors" ;;
    glow-beam-coarse | glow-beam-own-coarse) frames_check_needs="beamed coarse-beamed actors" ;;
    *) frames_check_needs=actors ;;
esac
# glow-cave-day's first viewpoint holds until its carrier has stopped, so its visit hears more ticks.
case "$1" in
    glow-cave-day) ticks=600 ;;
    *) ticks=300 ;;
esac
case "$1" in
    glow-beam-own-coarse) frames_run "$1" glow-beam-coarse "$ticks" synced --hand 1 ;;
    glow-beam-own) frames_run "$1" "$1" "$ticks" synced --hand 1 ;;
    *) frames_run "$1" "$1" "$ticks" synced ;;
esac
