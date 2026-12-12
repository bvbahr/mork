---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - Each budget the item lists is measured on rob1 with today's instruments (thread CPU, drawn terrain), reusing the limits slice's reports where they already measure it, and judged held, missed or unmeasurable, with its figure and the command that reproduces it
  - Terrain's GPU cost is refitted on drawn runs; GENERATION_WORK_P99_LIMIT is re-judged on thread CPU; D-6SOY4R5SXJMLFWWL's desk cap is rechecked
  - 'No budget, limit or target changes: every change proposed goes to the owner as a reviewed sheet'
---

# task/budgets-rob1

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-GFECP3LNSH53KGST perf: judge the confirmed budgets on rob1 with today's instruments

### Why
The owner confirmed D-CBCY4M2MH23FPM7A's budgets on rob1's Radeon (2026-12-10, drive-calls/2026-12-10-budgets-after-move.ask.json). Several of the figures they were checked against came from instruments that have since changed (wall time become thread CPU, terrain fitted before runs were drawn), so each budget is judged once on rob1 with today's instruments. Replaces B-34HS2RYG4D2XUCKU, written when the reference had moved to britkab2.

### Notes
- Headless: server tick 8 ms p99, client resident 2 GiB, join 5 s, bandwidth 256 / 64 kbit/s with 8 Mbit bursts, view distance 128 / 48 m. Recheck D-6SOY4R5SXJMLFWWL's desk cap under the server tick's CPU clock.
- Drawn: main-thread CPU 8 ms p99, no system over 3 ms; GPU 14 ms p99 and its shares, terrain 7 (D-ZNEPML7YU2PGJMU4), the crowd's share (B-RETNLXFQNLMZ63M3), first frame 0.5 s of the client's own work with the GPU ready (task/first-frame: 0.10 to 0.11 s), sokol's span a figure of its own, GPU memory 1 GiB.
- Re-fit terrain's GPU cost on runs drawn, which the measured window reports beside live pages; L-GD2FKL5WRNUN7H5R's per-page fit was made before the client drew runs.
- The pump, actors' pump, worker-job and generation work figures are thread CPU from task/pump-cpu and task/generation-cpu on; earlier ones were wall and do not compare. GENERATION_WORK_P99_LIMIT's 8 ms was set on wall time and is re-judged.
- The UI's text is Dear ImGui's: its frame cost is measured with the frame scenario here.
- The limit trials (slice/limits) measure much of this as a side effect; do it with them, not twice.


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
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
