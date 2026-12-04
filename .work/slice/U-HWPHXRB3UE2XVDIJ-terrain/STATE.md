---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The windowed client draws the terrain the visit wants, from paged shared GPU storage in one camera-relative draw (D-ZS43UVPNS5JBWJAV) under its own gpu-terrain span
  - Each chunk is lit and meshed by one core worker job reading its resident neighbours, into fixed session-block slots with paged mesh output (D-AHGQ7ATNXARUGNTS, B-O4KTBHGBSXQ62DL2); the design is recorded as a decision with its rob1 cost per chunk
  - Skylight starts from the seed's column tops, block light from per-block content values keyed by today's block names; the core carries the sim light model and a never-darker check runs in the suite (D-DN5S2O3ILYK6OQWP)
  - No main-thread system passes 3 ms p99 while chunks arrive; an edit from an in-process server test remeshes within a stated number of frames
  - The world draws to a 1280x720 target scaled to the screen, UI at native resolution (B-AZKRGORUVKFAE62N); sky, fog, camera paths and view radius come from content
  - 'Terrain joins the frame scenario: stamped rob1 runs fly the content views at the largest radius today''s slots hold and report terrain''s GPU p99 against 7 ms; a gap is backlog marked perf'
  - Near, far and cave shots on rob1 for the owner; spike/chunk-light is deleted, its records pointing at the core or by commit (D-D2ZAXHAV2YK3ZHCX)
---

# slice/terrain

## Purpose
Clients draw the streamed world on rob1 within terrain's share of the frame, so a player can see where they walk and dig

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-H3LI5JQDJXQXSKY3 Remesh off the main thread

### Why
Remeshing streamed chunks runs on the main thread: p99 3.1–3.4 ms per frame on turd1 and rob1 when new chunks arrive, which shows as frame spikes.

### Notes
perf. Move remeshing to workers writing into client-owned memory (relates to B-PLICD25XCQC7W5OI); keep edit remeshes prompt.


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
- 2026-12-04 phase initialize → execute
- 2026-12-04 rescoped to 6a terrain-draw after the coder's reading: interest (6a2), the sky summary (6a3), the full view (7) and the flashlight (10) split off
