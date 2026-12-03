---
phase: initialize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - A C + sokol client linking the Rust shared core through cbindgen talks to a Rust server over QUIC on loopback, builds from mise tasks on Linux and cross-builds for Windows; the findings are recorded as a decision
  - Chunk size (16³ or 32³) is chosen from relight, remesh and streaming costs measured on turd1, and recorded
  - Skylight in cubic chunks (column height map plus capped flood), cascaded sun shadows and one shadow-casting flashlight have frame costs measured on turd1, and the lighting model is recorded
  - A Dear ImGui inventory screen driven by Luau is judged by the owner, and the UI approach is recorded
---

# milestone/founding-spikes

## Purpose
Settle the founding choices that need measurement before real code: the C/Rust stack seam, chunk size with lighting, and the UI approach. Spike code is thrown away; only decisions and learnings are kept.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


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
- 2026-12-04 initialized
