---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - in play, the debug text shows fps, frame time, per-system CPU time, GPU time by pass and allocation churn, each over a recent window, from the same instruments the measured runs report
  - a key (and quitting) writes a profile file of the recent frames, naming commit, content and machine, to the player folder; the harness reads it
  - the standing frame run's figures do not move beyond run-to-run spread with the figures shown
  - the owner approves the layout from shots on a dert sheet
  - check, suite and CI green
---

# slice/perf-hud

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-24TW37W3BWZJVPCI Performance figures in the client's debug text: fps, frame time, per-system time, memory churn

### Why
TODO: the need or problem, and who has it.

### Notes
The owner asked on 2026-12-10, while planning to play branches on their own machine: the debug text (client/src/window_main.c#draw_text) should show performance figures live: fps, frame time, how long each system takes, and memory churn. Today the text shows only the visit's state (connection, ticks, chunks, terrain runs, actors, link); the numbers exist only in measured runs' reports.

The instruments are already there to read from rather than duplicate: client/src/measure.c (frame CPU and GPU times, main-thread systems in thread CPU, per D-NBONQOCRU2UWE2FN) and the counting allocator (allocation counts per frame; B-HFQL4VYHNZAJF3MU is allocation by code owner). One source for the report and the overlay, so they cannot disagree.

Open for design: a smoothed or windowed figure (mean and worst over the last second) rather than a flickering per-frame one; the GPU timer's cost and its vsync caveats (L-BPTSVAKYFEEHHH7C, L-OZNIB5CZTFPYQMXY) when it runs in play; whether the figures are always on or toggled by a key; layout is the owner's taste (shots on a sheet).
- notes The owner added on 2026-12-10: a way to collect profiles while testing in play. A key (or the client's quit) writes what the overlay reads, per frame over a recent window (frame, GPU and per-system times, allocations), with the commit, content and machine named, to a file in the player folder that the owner can send back (dert drop or files.lan) and the lead can read with the harness's tools, so a stutter seen in play becomes a profile to study. Same instruments and one source as the overlay; the file's shape is the reports' where it can be. A deeper capture (a Tracy-like timeline) is a design option to weigh, not assumed.
- notes The client already prints a timing summary on quit (per-system thread CPU, GPU timer by pass, frame interval, p50 to max; seen in the owner's play run of task/hand, 2026-12-10). The capture can start from that: the same summary, plus the per-frame window, written to the player folder.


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
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
