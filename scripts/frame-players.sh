#!/usr/bin/env bash
# The eight players' frame, two parts of the measured scenarios (scenarios.sh), `frame-players.sh <players|eyes>`:
# the server's eight seats taken on content/sets/players.libsonnet's roof, seven by headless players each moving its
# own way, walking, stepping sideways, backing away, jumping or building, and the eighth by the windowed client.
# Each reads the frame over a whole visit of the standing frame's ticks: `players` from the frame-players set's one
# viewpoint, which frames all eight dolls, the windowed client's own drawn whole as a camera path draws it; `eyes`
# from the eighth player's eyes on the frame-eyes set, looking down at its own striking arm and feet as it builds, so
# that the frame holds the own body's fill. Neither waits on the refresh: their work is what is judged (frames.sh).
# Neither judges the join, as frame-unsynced does: the windowed client joins as the seven seats load the same world
# on the same machine, so its join measures their load as much as its own.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "$0")/env.sh"
. "$(dirname "$0")/frames.sh"

# A walk is 0.3 of the way, the doll's walk gait's pace (walkers.sh); one that goes somewhere turns as it goes, so
# that it goes round within 1.4 m of its seat, short of the next one 2 m off. The builders build at the roof ahead
# of them at differing beats, placing more often than they break, so that what they stack stays within their reach
# (first-person.sh's placer): at 30 ticks a second the quickest builds about 2.4 times a second and the slowest about
# 1.9. Builders at a build every 7 to 13 ticks kept the near view from ever being meshed whole, so that the client's
# connect-to-near-meshed mark, which the run's gates want, never came; at these beats it does.
frames_seats=(
    "--hold forward,turn-left --pace 0.3"
    "--hold right,turn-left --pace 0.3"
    "--hold back,turn-right --pace 0.3"
    "--hold jump"
    "--place-every 21 --break-every 30"
    "--place-every 24 --break-every 33"
    "--place-every 27 --break-every 39"
)
case "${1:-}" in
    players) frames_run frame-players frame-players "$frames_standing_ticks" unsynced ;;
    eyes)
        frames_eyes=1
        # Looking down past a builder's pitch (dig.c's -0.1 turns), so that the striking arm and the tips of the feet
        # are in view, yet short of the shot of the legs' -0.2, at which the aim finds nothing to build at once the
        # first break has dug the roof at the player's feet: at -0.18 it builds at the roof below the eyes all visit.
        frames_run frame-eyes frame-eyes "$frames_standing_ticks" unsynced \
            --pitch -0.18 --place-every 21 --break-every 30
        ;;
    *) echo "usage: frame-players.sh players|eyes" >&2; exit 2 ;;
esac
