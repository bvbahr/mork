---
created: 2026-12-10
---

# B-NN2IDHGQDW4H4W6O (perf) A check holds the world's draw order that D-U7L7SO3U36QOEKYE rests on

## Why
Seven carriers in view are inside the GPU and terrain budgets only because the world draws actors first, terrain's pages by ring nearest first, and terrain's depth test strictly nearer (D-U7L7SO3U36QOEKYE). The picture is the same in any order, so a change that undoes one of the three passes CI and every shot, and the saving is lost silently until a measured run of seven carriers shows it. Whoever next touches the world pass, terrain's listing or its pipeline has nothing to tell them.

## Notes
- Done by task/sector-cull: `client/src/terrain_cull.c#list_runs`, checked by terrain_cull_test.c.
- The actors-first pass (window_main.c, `draw_world`) and the strict depth test (terrain.c, the terrain pipeline's `SG_COMPAREFUNC_LESS`) show in no unit test (`slice/night` and `night-budget` are closed): name the seven-carrier view in the standing measured runs (`tools/harness/trials.json`) as the figure that guards them, so a regression shows there.
- From overarching review 32, finding 7.
