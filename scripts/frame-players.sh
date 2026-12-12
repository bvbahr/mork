#!/usr/bin/env bash
# The eight players' frame, two parts of the measured scenarios (scenarios.sh), `frame-players.sh <players|eyes>`
# (and `beam`, `beam-glow`, below, which are no part of them):
# the server's eight seats taken on content/sets/players.ts's roof, seven by headless players each moving its
# own way, walking, stepping sideways, backing away, jumping or building, and the eighth by the windowed client.
# Each reads the frame over a whole visit of the standing frame's ticks: `players` from the frame-players set's one
# viewpoint, which frames all eight dolls, the windowed client's own drawn whole as a camera path draws it; `eyes`
# from the eighth player's eyes on the frame-eyes set, looking down at the roof it builds at, its own striking arm in
# view, so that the frame holds the own body's fill. Neither waits on the refresh: their work is what is judged
# (frames.sh).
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
# 1.9. Quicker beats can keep the near view from being meshed whole, so that the client's connect-to-near-meshed
# mark, which the run's gates want, may never come; at these beats it usually does, not always: of the eight
# flashlights' runs (`beams`) two of four never marked it, and the gate fails such a run.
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
        # At a builder's own pitch (dig.c's -0.1 turns), its striking arm in view as it builds at the roof ahead. A
        # steeper look would show the feet too, but once a break has dug through the roof the aim goes down the hole
        # past the player's reach and finds nothing more to build at: at -0.2 it built once in every visit, at -0.18
        # in one visit of three. At -0.1 it built all visit in every run.
        frames_run frame-eyes frame-eyes "$frames_standing_ticks" unsynced --place-every 21 --break-every 30
        ;;
    beam | beam-glow | beam-near | beam-glow-near | beams | beams-coarse | beams-probe)
        # eyes on the frame-eyes set (task/beam): the windowed client wields the kit's flashlight, its beam over the
        # roof it builds at beside the seven's glowsticks, or the glowstick as they do, which rounds interleave to
        # judge what a beam costs the terrain. `beams` has the seven wield their flashlights too, the most beams a
        # set carries, `beams-coarse` that over terrain coarse from 8 m out, so that the seven's beams, watched,
        # reach coarse faces; the `-near` ones are `beam` and `beam-glow` with coarse terrain from 32 m out, the
        # base set's from 48 m. `beams-probe` is `beams` with the windowed client counting what its beams do
        # (beam_probe.h): a diagnostic, its timings inflated by the counting and no acceptance run's.
        frames_eyes=1
        hand=1
        set=frame-eyes
        probe=()
        case "$1" in
            beam-glow | beam-glow-near) hand=0 ;;
            beams) frames_seats=("${frames_seats[@]/%/ --hand 1}") ;;
            beams-probe)
                frames_seats=("${frames_seats[@]/%/ --hand 1}")
                probe=(--beam-probe)
                ;;
            beams-coarse)
                frames_seats=("${frames_seats[@]/%/ --hand 1}")
                set=frame-eyes-coarse
                ;;
        esac
        case "$1" in beam-near | beam-glow-near) set=frame-eyes-near ;; esac
        frames_run "frame-$1" "$set" "$frames_standing_ticks" unsynced --hand "$hand" --place-every 21 --break-every 30 "${probe[@]}"
        ;;
    *) echo "usage: frame-players.sh players|eyes|beam|beam-glow|beams|beams-coarse|beams-probe|beam-near|beam-glow-near" >&2; exit 2 ;;
esac
