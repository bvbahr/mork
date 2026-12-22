---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-22
success_criteria:
  - The windowed client for Windows is built on sokol's OpenGL backend, and every world piece it draws on Linux (terrain, sky, carried light, actors, the light check and the shot) is compiled in and asked for there
  - A Windows machine whose OpenGL lacks what the world needs is told so in a content line and in the log, and does not crash
  - On a real Windows machine with a GPU the client draws the world, its shot matching Linux's by eye, and its log names the adapter and its GPU and CPU timings (the owner or a machine the owner names)
---

# task/windows-gl

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-QIIXAJKYZDVFKWZY Windows draws no world: run sokol's OpenGL backend on Windows (gl-first)

### Why
Windows is a target (D-ZUBHZMHMKQ6HQSFA), but its client draws no terrain, sky, carried light or actors. Every world piece is GL-only, and `window_main.c` turns the world off on D3D11. A player on Windows sees nothing of the world.

### Notes
- **Ruling (2026-12-13, `gl-first`):** run sokol's OpenGL backend on Windows now; port to D3D11 only if machines we support fall short. Needs GL 4.3 compute and storage-buffer capacity checked on a real Windows machine, and GL loading for the direct GL calls outside sokol.
- **If D3D11 is ever needed later:** the order is the world target and its blit, sky, carried lights and the light check, then terrain, then actors (D-URTLLUTTZOJWYH3K).
- **Checking it:** CI's `windows-run` is headless and proves no rendering; verifying GL 4.3 compute, adapter naming, timer queries and Windows thread-CPU timing (`QueryThreadCycleTime` vs `GetThreadTimes`'s ~15.6 ms tick) needs a real Windows host with a GPU.
- Asked on sheet `drive-calls/2026-12-13-owner-calls/2026-12-13-owner-calls.ask.json` on the mork shelf (2026-12-13).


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
