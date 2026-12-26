---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-16
success_criteria:
  - Native-target magenta captures show no unexplained interior clear samples in the cave, camera-step, grazing, chunk-border and level-border views
  - No new fringes, flicker, light leaks or lost openings against a conforming reference; the owner judges the look
  - The suite, dispatched CI and the existing light checks (enclosed-sky, glow-cave, glow-cave-day, glow-beam, glow-beam-coarse, darkened-terrain) pass, unrelaxed
  - A measured scenarios run on the reference machine against main shows terrain GPU p99 and the frame budgets held
---

# task/terrain-pinholes

## Purpose
The owner sees sky-coloured single-pixel specks on terrain (screenshot on the shelf, white-pixels/). Investigation (branch task/white-pixels, debug only) traced the reproduced specks to T-junctions from greedy merging in Mesher::merge; astra's review (white-pixels-review-r1) holds the cause well supported but not proven for the owner's screenshot, and prefers an exact fix: unmerged or conforming meshes over expanding quads.

## Scope
In: `Mesher::merge` removed: every face is a quad of its own, fine and coarse. The packed quad format keeps its size
field (coarse quads are cells wider than a voxel).
Out: conforming splits (option 3) and in-plane expansion (option 1), kept only for the case no-merge breaks a budget;
the quad format, the shaders, the page budgets (unchanged, see Evidence).

## Context & constraints
White-pixels review r1 (shelf, white-pixels/) holds the cause well supported and prefers an exact fix, no-merge as the
measured baseline. Merging is a mesher choice no content can name, so no switch: content decides a switch only if one
is warranted, and none is, since a switch would keep the defect reachable.

## Next
Closed with the owner's answers of 2026-12-26.

## Evidence
Everything below is on the project's dert shelf, `terrain-pinholes/` (tally.txt, the shots, the capture sets and
scripts), beside `white-pixels/` (the investigation and review r1).

**Decision: no merging fits.** Occupancy and drawn runs, the production view (128 m, coarse beyond 48 and 96 m, mesh
pages 72/21/13 a column, which make 33232 pages), `harness run frame-unsynced trial-view-128` in software, merged
against unmerged, every chunk meshed in both:

| | merged | unmerged |
|---|---|---|
| live pages | 11273 (34 % of the pool) | 11869 (36 %), +5.3 % |
| runs drawn, last frame | 9560 | 10246, +7.2 % |

No meshes were refused for want of pages, so the budgets stand.

**Measured scenarios on the reference machine**, `mise run deploy U-NV5NTZELGRFDECP2 scenarios`, this branch's
8af6385e against main's 76a1f571 (same figures of the same two valid runs, one run each, so a few per cent is noise):

| figure | main | no merging |
|---|---|---|
| frame-unsynced gpu-terrain p99 | 4159 us | 4351 us |
| frame-players gpu-terrain p99 | 4991 us | 5439 us |
| frame-eyes gpu-terrain p99 | 4735 us | 5375 us |
| gpu p99 (unsynced, players, eyes), budget 14000 us | 5631, 7999, 7551 us | 5823, 8447, 8319 us |
| frame p99 (unsynced, players, eyes), budget 8000 us | 2335, 1471, 2591 us | 2303, 1535, 1375 us |
| gpu-upload p99 (unsynced, players, eyes) | 543, 181, 157 us | 443, 185, 207 us |
| terrain-upload p99 (unsynced, players, eyes) | 1407, 419, 1119 us | 1423, 435, 331 us |
| terrain-cull p99 (unsynced, players, eyes) | 1343, 379, 1039 us | 1359, 383, 291 us |
| viewer pages live, drawn / most | 14455 / 16360 | 15120 / 17074 |
| resident (unsynced) | 140.3 MB | 140.4 MB |

The terrain GPU p99 rises 0.2 to 0.6 ms (5 to 14 %), the least on the 128 m standing view; every frame budget holds
(gpu p99 at most 60 % of its budget). The run fails, on main as on this branch, for the server tick figures only
(`world.tick`: hunt32, hunt128 and run tick cpu 12 to 17 ms over 8 ms, within 6 % of main's own), which no mesh
change reaches; they are a defect already on main, not this unit's.

**Native-target magenta captures** (the world target's pixels, before the blit; llvmpipe, 1280x720; sets in the shelf,
merged against `MORK_DEBUG_NO_MERGE`, a debug switch kept out of the tree). A pinhole is a clear component of at most 6
pixels with no other clear within 3 pixels:

| view | merged | unmerged |
|---|---|---|
| cave interior (settle, 4 steps of 3 cm, both walls grazing) | 0 | 0 |
| chunk borders, grazing, pit, open (surface set, 8 views) | 3 | 0 |
| level borders, rings at 52 and 100 m, four directions | 1, 4 | 0, 0 |
| ridge, steps of 3 cm, north, down-west, east (7 views; east not controlled, see below) | 33 | 14 |
| ridge at 2x the target, same views | 40 | 6 |
| east alone, settled 40 s at its own eye and held 10 s more (identical resident terrain, 11500 runs merged, 12309 unmerged) | 1 | 0 |
| east alone at 2x | 3 | 0 |

The cave did not reproduce the owner's specks even merged. The ridge's east view in the 7-view sequence is not a
controlled comparison: its magenta differs by 5874 pixels between merged and unmerged because the eye arrived from a
flight and the terrain was not equally resident; its tallies (and the 2x ones, which differed by 15128) say nothing about
merging. The repeat, with the eye settled in place and held again, is stable (87898 and 87899 clear pixels, merged and
unmerged, the same in both holds), and shows 1 pinhole merged, 0 unmerged; 3 and 0 at 2x.

Where the ridge's 14 unmerged pinholes are, compared at the same place in the native and the 2x shot of each view
(components of any size counted; `scale.py` on the shelf):
- 11 touch the top pixel row (settle 3, step-1 3, step-2 2, step-3 2, north 1). At 2x each is a larger clear component
  at the same place, 4 to 23 pixels, so they are openings cut by the target's edge, not single-sample cracks.
- 3 are interior: north (1129,181) 4 px, which is a 20 px component at 2x; step-1 (720,230) 1 px and settle (720,228)
  3 px, which have nothing within 3 pixels at 2x. The 2x shots have their own extras at (1441,455) in step-2 (3 px) and
  step-3 (6 px), absent at native; the growth I first noted there belongs to those two views alone, not to settle or
  step-1.
- All 14 vanish when the same views are captured with every chunk meshed fine (coarse beyond 200 and 300 m): then 9
  pinholes remain over the 7 views: 5 are the one slit at (956,101..111) (1 to 4 px at native, about twice as wide at
  2x, so a real narrow opening that merging has too) and 4 are single pixels elsewhere. So the 14 depend on the coarse levels, and the two native-only
  specks at (720,228..230) are not explained by merging: they are most likely coarse-to-fine border cracks, which
  removing merging does not address. (With all-fine meshing the merged views have 28 pinholes, the unmerged 9.)
There is no geometric coverage reference, and llvmpipe is not the reference GPU's rasteriser. The reference machine's
own captures were not taken (no capture path ships in a bundle). The first criterion is therefore met for the cave,
chunk borders, grazing and the sampled level borders, and for the ridge only up to the three interior clears above.

**Gate and light checks:** `mise run check`, `mise run analysis` and `timeout 10m mise run test` pass (the first test
run's one failure, allocation's network-runtime rise, is a server-only test that passed alone and in the rerun under
less load); `harness run` of sky-day-enclosed, sky-night-enclosed, glow-cave, glow-cave-day, glow-beam,
glow-beam-coarse and darkened-terrain (which must fail the check, and does) all exit 0 with the software renderer,
unrelaxed.

**CI**, dispatched on 4a3f3a3c (the tip's code; later commits change this file only), run 49910699467: linux,
windows and windows-run pass. The first linux attempt failed the suite's drawn-steps budget (121 s of 105 s, suite 143 s
of 151 s) under a noisy runner; main's own runs of the day took 93 to 110 s there, one over budget too. The rerun of
the failed job passed: drawn steps 100 s of 105 s, suite 123 s of 151 s. "Test times against main": 1482 tests against
main's 1514 (the branch is behind main), test-seconds 346.5 against 335.4 (+11.1; the first attempt 409.0, +73.6). The
drawn steps sit close to their budget, so the 7 % more runs in software may cost a little there.

**Not done:** the owner's look in play (fringes, flicker, lost openings against a conforming reference), which comes
after the merge, on the demo.
- owner, drive-calls/2026-12-17-demo-looks pinholes-look = gone-clean: on the demo at a28e0e9e the specks are gone and nothing new shows (no fringes, flicker, leaks or lost openings); the look criterion holds
- The owner, 2026-12-26 (sheet drive-calls/2026-12-26-open-questions on the shelf, three-specks = close-and-repeat): the work closes with the three interior clears left, and the same views are repeated on the new ground (the backlog item under Harvest). That revises the first criterion.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision (D-OOURY6SFPK5UVMSN): the terrain mesher never merges faces; merging can make a T-junction wherever neighbouring segmentation
  differs, and no-merge costs 5 % pages, 7 % runs and 0.2 to 0.6 ms of terrain GPU p99 on the reference machine,
  against 14 ms of budget. It is not a watertightness guarantee: across coarse levels it changes nothing.
- [x] learning (L-YFDPLITJFN2NWAC6): in the sampled views (cave, chunk borders, grazing, level-border rings, a settled east) removing merging
  removed the isolated pinholes (33 to 14 on the ridge, 3 to 0, 4 to 0), and a settled view is stable to a pixel; the
  ridge's residuals depend on the coarse levels and are not shown to be merging's. A clear-colour capture of the native
  target (magenta) is the cheap way to see them, a view must keep its eye in open air (the facing cull shows rock from
  inside as holes), and a merged-against-unmerged view needs the eye settled in place, or the terrain differs
- [x] backlog (B-UWYWBNX6R6JEGO25): ridge views keep a few isolated clears that depend on the coarse levels, (720,228) and (1129,181) in
  the ridge set; probably coarse-to-fine border cracks, not looked at
- [x] dropped, as the whole load scenario has no failed check on main since (318951ee5, 2026-12-26): the server tick figures hunt32, hunt128 and run (12 to 17 ms cpu p99 against 8 ms) break `world.tick` on
  main, so every scenarios run fails on them; they need their own unit
- [x] dropped, as nothing asks for it: the mesher's quad format still carries a width and height for fine quads, which are now always 1 by 1; a
  coarse quad needs them, so they stay until the coarse path is looked at again
- [x] perf: done: runs, pages and a scenarios run measured against main; not done: the reference machine's own native
  captures, a repeat run of the scenarios for noise; gaps: terrain GPU p99 up to +14 % (frame-eyes), inside budget

## Log
- 2026-12-16 initialized
- 2026-12-16 phase initialize → execute
- 2026-12-16 review r1 fix round: ridge residuals compared native against 2x, east repeated settled, claims narrowed
- 2026-12-16 merge switch weighed and refused; no-merge measured (runs, pages, scenarios, captures) and made the change
