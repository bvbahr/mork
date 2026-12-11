---
created: 2026-12-10
---

# B-NN2IDHGQDW4H4W6O (perf) A check holds the world's draw order that D-U7L7SO3U36QOEKYE rests on

## Why
Seven carriers in view are inside the GPU and terrain budgets only because the world draws actors first, terrain's pages by ring nearest first, and terrain's depth test strictly nearer (D-U7L7SO3U36QOEKYE). The picture is the same in any order, so a change that undoes one of the three passes CI and every shot, and the saving is lost silently until a measured run of seven carriers shows it. Whoever next touches the world pass, terrain's listing or its pipeline has nothing to tell them.

## Notes
- The ring bucketing in `list_seen` (client/src/terrain.c) is pure logic: a page's ring, its clamp at `TERRAIN_RINGS - 1`, and the two-pass placement by each ring's count. Split it from the frustum test and the run listing so `unit-test` (client/src/unit_test.h) checks that every seen page is listed once and that rings never decrease along the list, as kit_keys_test.c does for five lines.
- The actors-first pass (window_main.c, `draw_world`) and the strict depth test (terrain.c, the terrain pipeline's `SG_COMPAREFUNC_LESS`) show in no test: name the seven-carrier view in slice/night's task 7 (night-budget) measured run as the figure that guards them, so a regression shows there.
- From overarching review 32, finding 7.
- Its first note is done (task/sector-cull): the ring ordering is split out in client/src/terrain_cull.c's list_runs, and terrain_cull_test.c checks the rings never decrease. Its second, the actors-first pass and the strict depth test, stays.
