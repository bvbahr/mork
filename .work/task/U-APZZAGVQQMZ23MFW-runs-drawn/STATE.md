---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - the measured window reports live pages and runs drawn as two labelled counts, runs drawn from the renderer's own count
  - slice/limits DESIGN.md names them as the code prints them (no 'pages drawn')
  - every reader of the measured window's output (scripts, trial, docs) follows
  - CI green
---

# task/runs-drawn

## Purpose
The measured window's `window:` lines report the live page count as if it were the load drawn; report the live pages and the renderer's runs drawn as two labelled counts, so the view trial reads the terrain actually drawn.

## Scope
In: client/src/measure.c (and what feeds it the renderer's `drawn_count`), every reader of the `window:` lines (scripts/, mise-tasks/, the trial), slice/limits DESIGN.md's wording.
Out: client/src/display.c (another coder's); a second count of runs drawn.

## Context & constraints
The renderer already counts the runs it draws (`MorkTerrainRenderer.drawn_count`, terrain.c), which window_main.c's text prints as "runs drawn".

### Origin
Promoted from backlog: B-B2NZVGMGMPH5K5VA The measured window reports live pages and drawn runs apart

### Why
The view trial asks for the load actually drawn, but client/src/measure.c prints `pages_live`, taken from the live page table before terrain.c drops invisible chunks and picks drawable runs, so two views can report one page count while drawing different amounts of terrain.

### Notes
- Overarching review 10, finding 3. Label the existing count `live pages` and report the renderer's `runs drawn` (already counted for window_main.c's text); rename "pages drawn" in slice/limits DESIGN.md (the view trial and the table of what is recorded) to match.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
CI green (48232309610); the lead's review and merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1 (two labelled counts): `window:` now ends `<pages> live pages, <runs> runs drawn`, the runs being `TerrainRenderer.drawn_count` passed into `measure_frame_end` by window_main.c (the count its status text and shot line already print); no second count. measure.h's contract says what each is.
- Criterion 2 (DESIGN.md): slice/limits DESIGN.md's view trial ("beside the live pages and the runs drawn"), the `window:` line (brought to the code's whole format, open and close counts and the void suffixes, citing measure.h) and the KPI table's "the load drawn" row name them as printed; no "pages drawn" left in it.
- Criterion 3 (readers): the only parser is scripts/frames.sh, which reads `window: none` and the `; not whole at close` / `; short of` suffixes; both stay after the counts, so it follows unchanged. No trial driver exists yet (tools/harness is planned). The same misnomer in the core's docs is fixed: `MorkWorldStats.pages_live` ("Mesh pages drawn" → live), `PageList.live`, the replica test's message and world.rs's walk line ("mesh pages live").
- Criterion 4 (CI green): run 48232309610 on 81382c19, linux and windows jobs green.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] backlog: L-GD2FKL5WRNUN7H5R's title and D-CBCY4M2MH23FPM7A ("a count of pages drawn") name terrain's cost in "pages drawn"; the client now draws runs (D-ZNEPML7YU2PGJMU4) and the window reports `runs drawn`, so check whether those records' unit should read runs drawn, or say the pages were the unit when measured (the lead's records)

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 window: reports live pages and runs drawn; limits DESIGN.md and the core's page docs follow
- 2026-12-09 phase execute → finalize
