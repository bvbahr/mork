#!/usr/bin/env bash
# The eight players' frame, two parts of the measured scenarios (scenarios.sh), `frame-players.sh <players|eyes>`
# (and the beam runs and the walk run below, which are no part of them):
# the server's eight seats taken on content/sets/players.ts's roof, seven by headless players each moving its
# own way, walking, stepping sideways, backing away, jumping or building, and the eighth by the windowed client.
# Each reads the frame over a whole visit of the standing frame's ticks: `players` from the frame-players set's one
# viewpoint, which frames all eight dolls, the windowed client's own drawn whole as a camera path draws it; `eyes`
# from the eighth player's eyes on the frame-eyes set, looking down at the roof it builds at, its own striking arm in
# view, so that the frame holds the own body's fill. Neither waits on the refresh: their work is what is judged
# (frames.sh).
# Neither judges the join, as frame-unsynced does: the windowed client joins as the seven seats load the same world
# on the same machine, so its join measures their load as much as its own.
# `walk` is `eyes` with the windowed player walking where the seats do instead of building, so that what the
# frame is made of is the walk predicted: its stamp and replay in `actors-script` (the C walk's `play_step`,
# which holds the walk's preparation and the pose it shows at the end of the frame) and the rebase in `pump`
# (`show_own_word`), the frame whole in `frame`. It is a measurement of the prediction's cost with no budget
# of its own, the standing frame's budgets applying to its frame as they do to eyes', and no scenario holds it
# (frames_walk_gates, below, rejects a run whose player did not walk).
# `build` is `eyes` under the owner's `rtt-100` impairment (50 ms latency and 2% loss each way, seeds 1 and 2, with
# the seven seats impaired symmetrically), gated by `--settle` on the windowed client and every seat so builders
# build only once the view has settled (`client/src/settle.h`) and the visit's
# ticks, timings and `builds predicted:` counts cover the settled window alone; `frames_build_gates` rejects a run
# with no predicted build or no overlay job in the settled window.
set -euo pipefail
shopt -s inherit_errexit
. "$(dirname "${BASH_SOURCE[0]}")/env.sh"
. "$(dirname "${BASH_SOURCE[0]}")/frames.sh"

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
# frames_walk_gates: what a `walk` run must show on top of the frames' own gates (tools/harness/src/frames.rs): that the windowed
# player walked, by the server's own word of it, and that the walk's replays were compared while it did, not the
# seats' totals, and that the rows the walk is charged in were counted on the frames it walked.
frames_walk_gates() {
    frames_walk_moving=$(grep -m1 '^walk moving: ' "$frames_client_log" || true)
    [ -n "$frames_walk_moving" ] || frames_fail "the client reported no walk"
    frames_walk_path=$(sed -nE 's/^walk moving: path ([0-9.]+) m .*/\1/p' <<< "$frames_walk_moving")
    awk -v path="$frames_walk_path" -v least="$frames_walk_path_least_metres" 'BEGIN { exit !(path + 0 > least + 0) }' \
        || frames_fail "the server's word has the player walk ${frames_walk_path:-no} m, at most $frames_walk_path_least_metres m: it stood still"
    for frames_walk_count in comparable steps; do
        frames_walk_n=$(sed -nE "s/.*, $frames_walk_count ([0-9]+),.*/\1/p" <<< "$frames_walk_moving")
        [ "${frames_walk_n:-0}" -ge "$frames_walk_least" ] \
            || frames_fail "the walk counted ${frames_walk_n:-0} $frames_walk_count while it moved, fewer than $frames_walk_least"
    done
    for frames_walk_row in pump actors-script frame; do
        frames_walk_rows=$(awk -v name="$frames_walk_row" '$1 == "timing" && $2 == name { print $(NF - 1) }' "$frames_client_log")
        [ "${frames_walk_rows:-0}" -ge "$frames_walk_least" ] \
            || frames_fail "the $frames_walk_row row counted ${frames_walk_rows:-0} frames, fewer than the $frames_walk_least a walk of this visit takes"
    done
}

# frames_build_gates: what a `build` run must show on top of the frames' own gates (tools/harness/src/frames.rs): that the
# windowed player predicted at least one build, had at least one build outcome land, and ran at least one
# overlay job in the settled window.
frames_build_gates() {
    frames_builds_line=$(grep -m1 '^builds predicted: ' "$frames_client_log" || true)
    [ -n "$frames_builds_line" ] || frames_fail "the client reported no predicted builds"
    frames_builds_landed=$(sed -nE 's/^builds predicted: sent [0-9]+, judged ([0-9]+) landed .*/\1/p' <<< "$frames_builds_line")
    [ "${frames_builds_landed:-0}" -ge 1 ] \
        || frames_fail "the client predicted ${frames_builds_landed:-0} builds in the visit, fewer than 1"
    frames_builds_outcomes=$(sed -nE 's/.*, outcomes ([0-9]+) landed .*/\1/p' <<< "$frames_builds_line")
    [ "${frames_builds_outcomes:-0}" -ge 1 ] \
        || frames_fail "the client had ${frames_builds_outcomes:-0} build outcomes land in the visit, fewer than 1"
    frames_builds_overlays=$(sed -nE 's/.*, overlays ([0-9]+),.*/\1/p' <<< "$frames_builds_line")
    [ "${frames_builds_overlays:-0}" -ge 1 ] \
        || frames_fail "the client ran ${frames_builds_overlays:-0} overlay jobs in the visit, fewer than 1"
}

if [ "${BASH_SOURCE[0]}" = "$0" ]; then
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
        walk)
            # As eyes, the windowed player walking the circle the seats walk (frames_seats' first), not building: it
            # keeps the roof under it and its eyes where eyes' look down at, and holds its keys once the server has
            # stepped it and it stands (walk.c). One a tick as the walk is sent, so that a visit of
            # frames_standing_ticks has the replays it is judged by: at least a tenth of them compared over the walk,
            # a tenth being what a join's first second and the circle's turns leave of a whole visit's ticks with room.
            frames_eyes=1
            frames_walk_least=$((frames_standing_ticks / 10))
            frames_walk_path_least_metres=1
            frames_run_gates() { frames_walk_gates; }
            frames_run frame-walk frame-eyes "$frames_standing_ticks" unsynced --hold forward,turn-left --pace 0.3
            ;;
        build)
            # As eyes, unsynced, under the owner's rtt-100 impairment (50 ms + 2% loss each way: server seed 1,
            # windowed builder seed 2, seats seeds 3..9), with --settle on the windowed client and every seat so
            # builders wait until their view has settled and the standing ticks and counts cover the settled window.
            frames_eyes=1
            frames_server_args=(--link-latency-ms 50 --link-loss-permille 20 --link-seed 1)
            for frames_seat_idx in "${!frames_seats[@]}"; do
                frames_seats[frames_seat_idx]="${frames_seats[frames_seat_idx]} --latency-ms 50 --loss-permille 20 --seed $((frames_seat_idx + 3)) --settle"
            done
            # ui-script runs at load before the settle clear; mesh-job and worker-job still have work in the window
            # (overlays and remeshes), so the judge's on-work list drops ui-script alone.
            frames_reported_on_work='mesh-job worker-job'
            frames_run_gates() { frames_build_gates; }
            frames_run frame-build frame-eyes "$frames_standing_ticks" unsynced \
                --latency-ms 50 --loss-permille 20 --seed 2 --settle --place-every 21 --break-every 30
            ;;
        beam-night)
            # Glow's midnight viewpoints watch one player with the spawn kit's glowstick. The windowed client
            # takes the flashlight, as in beam, but waits on the refresh as play does.
            frames_seats=("")
            frames_run frame-beam-night glow "$frames_standing_ticks" synced --hand 1
            ;;
        beam | beam-glow | beam-near | beam-glow-near | beams | beams-coarse)
            # eyes on the frame-eyes set (task/beam): the windowed client wields the kit's flashlight, its beam over the
            # roof it builds at beside the seven's glowsticks, or the glowstick as they do, which rounds interleave to
            # judge what a beam costs the terrain. `beams` has the seven wield their flashlights too, the most beams a
            # set carries, `beams-coarse` that over terrain coarse from 8 m out, so that the seven's beams, watched,
            # reach coarse faces; the `-near` ones are `beam` and `beam-glow` with coarse terrain from 32 m out, the
            # base set's from 48 m.
            frames_eyes=1
            hand=1
            set=frame-eyes
            case "$1" in
                beam-glow | beam-glow-near) hand=0 ;;
                beams | beams-coarse) frames_seats=("${frames_seats[@]/%/ --hand 1}") ;;
            esac
            case "$1" in
                beam-near | beam-glow-near) set=frame-eyes-near ;;
                beams-coarse) set=frame-eyes-coarse ;;
            esac
            frames_run "frame-$1" "$set" "$frames_standing_ticks" unsynced --hand "$hand" --place-every 21 --break-every 30
            ;;
        *) echo "usage: frame-players.sh players|eyes|walk|build|beam|beam-night|beam-glow|beams|beams-coarse|beam-near|beam-glow-near" >&2; exit 2 ;;
    esac
fi
