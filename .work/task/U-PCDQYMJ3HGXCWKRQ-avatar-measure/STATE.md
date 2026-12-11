---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - A frame run on the reference machine with eight animated players in view (walking, striking, building) records actors CPU and GPU and the own body's fill, judged against D-CBCY4M2MH23FPM7A's frame and tick budgets, with machine, load and code recorded (D-RD4M4XKIL3AKTVZI)
  - The avatar slice's perf line written from it, with any breach named
  - Shots of first person and of another player in each state on the dert shelf for the owner's sheet
---

# task/avatar-measure

## Purpose
Eight animated players held to the frame and tick budgets on the reference machine (avatar's criterion 4), with shots and feel for the owner's criterion 5

## Scope
In: the eight players' frame as two drawn parts of the measured scenarios (frame-players: all eight dolls in view; frame-eyes: from one player's eyes looking down at its own body), as content sets and scenario steps; a measured scenarios run on the reference machine judged against D-CBCY4M2MH23FPM7A; the slice's perf line; shots of first person and of another player in each state.
Out: fixing a breach the run finds (a backlog item, or the owner's call on a budget); the owner's sheet (the lead's).

## Context & constraints
- On main the measured frame parts drew no player: frame-unsynced flies the base set with three crowd actors, and the world scenario holds the server's tick with eight players (seven crowd clients and a viewer) but draws nothing. The frame with players in view is new here.
- The players' seats reuse walkers.jsonnet's flat roof and frames.sh's seated headless players, generalised from one watched player to a list (frames_seats); a run from the eyes reuses --eyes (frames_eyes).
- A measured window (view.json's `measure`) cannot hold builders: each edit leaves a chunk to be meshed again, and the window's warm-up starts over whenever the view is not whole. Both parts read the whole visit of the standing frame's ticks, as frame-unsynced does.
- The seven headless players run on the reference machine beside the windowed client, as the crowd's clients do in the world scenario: their CPU is the run's own, not other load.
- Adding parts changes the scenarios' setup (the stamps of its parts), so the store's baselines and anchor no longer match a run with them: the lead pins a new anchor once main carries it.

## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
