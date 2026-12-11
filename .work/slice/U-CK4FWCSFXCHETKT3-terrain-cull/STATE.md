---
phase: initialize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The terrain cull rejects whole off-screen regions in one test (blocks of chunks, or the design's chosen grouping), and its per-frame work no longer grows with every live page, with the reason in the code
  - Three judged runs on the reference machine (`mise run deploy <unit> frame-unsynced`) keep terrain's system.max under 3 ms, and terrain's GPU and the frame's p99 are no worse than the merge base's
  - What the client draws is unchanged, the same pages seen in the window scenarios' shots, with a test that the new cull lists exactly the pages the page-by-page cull lists over a scripted view
  - mise run check and mise run test pass
---

# slice/terrain-cull

## Purpose
The terrain step's spike over its 3 ms system.max is its cull walking every live page every frame; the owner keeps 3 ms and has a cull that rejects whole off-screen regions at once scoped as a slice of its own (terrain-cull sheet, cull: scope-cull, 2026-12-11).

## Scope
In: grouping the live pages so the cull tests blocks of chunks before pages (in the renderer, the core's live-page list, or both, as the design weighs); the cull's timing (`terrain-cull` inside the terrain step); a design that also weighs moving the cull off the frame thread or onto the GPU and says why it takes or leaves each.
Out: the 3 ms budget (the owner's, kept); the view distance (a visible change, the owner's); terrain's GPU cost (D-ZNEPML7YU2PGJMU4); renaming the `terrain-upload` timing (its own backlog item).

## Context & constraints
- Until this lands, a terrain step over 3 ms fails a scenario run and costs a confirmation run out of the daily cap: the owner accepted that over a temporary raise.
- task/terrain-spike's Evidence (in its last version, `dev-proc dig U-TXGDYQSKBDJBYEKG`) holds the measured case: `list_seen` is nearly all of the cull, up to 22,115 live pages in 12,256 chunks at the 128 m view's wide end, at most 6,411 seen; about 30 µs a thousand pages at the median frame, about 90 at the wide end; micro-optimising the loop did not move it, and testing each chunk once saves at most about 18 %.
- The core's live-page list is mostly grouped by chunk already (13,600 changes of chunk along 22,115 pages).
- Records to read: `$DP find "terrain cull chunk page renderer frame budget"`; D-CBCY4M2MH23FPM7A (the budget), D-PSG42SGCEEZ762OS (static allocation: any hierarchy is sized from declared capacities).

### Origin
Promoted from backlog: B-CTMK6BEQ2XTF4SEV Cull terrain by chunk, not by page

### Why
Culling runs on the main thread inside terrain-upload, a system held to 3 ms (D-CBCY4M2MH23FPM7A), and its cost grows with the view, so a longer view or more players only make it worse.

## Next
Initialize: a DESIGN.md that weighs the grouping (blocks of chunks in the renderer or the core), the cull off the frame thread, and on the GPU, then the plan.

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
- 2026-12-11 initialized from B-CTMK6BEQ2XTF4SEV on the owner's call (terrain-cull sheet, cull: scope-cull); terrain-spike's bound and judged-run criteria carried here
