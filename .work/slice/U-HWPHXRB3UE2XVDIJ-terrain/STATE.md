---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The windowed client draws the terrain the server streams, lit by the skylight summary and never darker than the sim (D-DN5S2O3ILYK6OQWP), from paged shared GPU storage in one camera-relative draw (D-ZS43UVPNS5JBWJAV)
  - Meshing and lighting run on core workers writing into fixed slots of the session block (D-AHGQ7ATNXARUGNTS); the main thread spends no system over 3 ms p99 while chunks arrive, and edits remesh promptly
  - Chunk and mesh slots are recycled by interest distance with a fixed high-water, so a view walking in a straight line holds its footprint; nothing allocates after the session block freezes
  - The view reaches 128 m horizontally and 48 m vertically, the far part drawn coarser, with no gaps or cracks the owner would notice in play
  - The world is drawn to a 1280x720 target scaled to the screen (B-AZKRGORUVKFAE62N), UI at native resolution
  - 'Terrain joins the frame scenario: stamped rob1 runs fly the suite''s views and report terrain''s GPU p99 against its 7 ms share and every main-thread system against 3 ms; gaps are backlog marked perf'
  - The owner judges the look in shots and in play; spike/chunk-light, and spike/workers once nothing points at it, are deleted (D-D2ZAXHAV2YK3ZHCX)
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
