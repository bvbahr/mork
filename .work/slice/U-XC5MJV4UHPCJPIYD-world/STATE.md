---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - The real core generates chunks from the terrain seed (D-FM5HROUS7T3JWQNK, D-BRJGP6EVDI7UABQI) on its workers, writing into client-owned slots per D-AHGQ7ATNXARUGNTS
  - The server streams the seed and edits to each client, with per-chunk hash checks and a refetch after a gap (D-X64KZJS6PXJEYSZI)
  - An edited chunk is stored whole and versioned, as the save will hold it (D-XKHGXTMKAA3T5NQO), and a scripted edit reaches every client
  - 'A headless scenario test: two or more scripted clients agree on every chunk hash after edits, also through the link conditioner under loss, inside the suite''s budget'
  - Streaming bandwidth and server tick time are measured by the scenario against D-CBCY4M2MH23FPM7A, and the session block is sized from a stub announcement until slice 5 lands
---

# slice/world

## Purpose
The server generates one world from the terrain seed and streams it, with edits, to every client, so slice 6 can render and play it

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
- 2026-12-04 phase initialize → execute
