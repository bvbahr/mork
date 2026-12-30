---
phase: execute
parent: U-4BNMJ2AID7YTGCND
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - The owner starts one command from a checkout and walks, jumps, digs and builds on the new map's faceted ground in the real client, over its roads and through its tunnels
  - 'What is drawn is what a body stands on: ordinary walking over it brings no correction from the server that one sees'
  - Zombies hunt a player over the same ground
  - A second player joins, and both see the same digs and blocks
  - What it leaves out or has not proven is one list, each with what it costs in play, as what has to be done before main
---

# task/playable-ground

## Purpose
The first version of the new world that can be played: ground, body and map in one build. Nothing of them has been played together so far, and what the owner feels there decides more than another proof on paper.

## Scope
In:
- the map's ground as nodes for each chunk, the same on the server and the client
- walking, jumping, climbing, digging, placing and shooting on it, and zombies near and far
- drawing it in facets, near by and far enough to find one's way
- stand-in buildings where the map has places
- one command that starts it, and the list "Before main"
Out:
- a merge to main: what is on the list comes first, and the horde's lead has a say in it
- the study's light, haze, trees and models, which come on top of it as the next version
- squares that arrive in time under every load (task/square-table), the worst square, and whatever only a rare case meets

## Context & constraints
- The owner, 2026-12-25: "don't get too bogged down in the details in the first MVP revision". They agreed to have it playable first, with rare faults written down and mended after they have played. The rule that even the worst square fits the pace holds for main.
- It is a first version of the final form and no stopgap. Where something is thrown away later, it stands behind the seam that the final part will fill.
- The branch task/new-ground is main with task/facet-body and task/map-squares merged in.
- The owner has played it, 2026-12-26 (sheet new-looks, drive-calls/2026-12-26-new-looks on the shelf): moving, digging and building feel right.
  - Fault they found: the mark on the aimed block is sometimes two blocks tall (picture `owner-tall-outline.png` beside the sheet). The cause (read in the code, 2026-12-26): a thin wedge of ground (a sliver) is dug together with the block that owns it, and the mark frames every cell of that dig at full size (`aim_faceted`, core/src/build.rs). The mend: the mark frames the one block that is dug, at a block's size, and the dig stays as it is.
  - No to bare rock by steepness (987c72732): "the block should be what it _is_, so if it is grass, then it looks like grass - if it _is_ rock, then it looks like rock". They picked "No, grass there too", but said on 2026-12-26 in session: "i didn't say that steep ground should be grass, though / i said that blocks should be the material that they are, no matter it steepness". So two rules, and none that names grass:
    - What is drawn is always the block that is there, near and far, a sliver as the block that owns it.
    - Steepness never decides what a block is. Its layer does: the place's top material over the whole skin of the ground, then soil, then rock. Today steep places are real rock blocks that the generator lays because they are steep; that goes.
    - What follows today: the generator knows one top material, grass, for all five kinds of country, so steep ground comes out as grass too, for want of any other. Asked whether crags and mountains should have real rock as their ground, flat or steep, the owner said yes (2026-12-26). They were told that pictures of both come before it goes in. `PLAN.md`, "Rock as a country's own ground".

## Next
The first version is whole, played by the owner, and feels right (Context, 2026-12-26): `mise run play-new-ground --fresh` from task/new-ground, `2` for a second player. The round of fixes after that play is in task/new-ground at 7aae58cb2, with main as of 901c445db: the aim mark follows what is drawn, and the ground looks like the block it is, however steep (D-A5UPBR5U7245ETQY; three reviews, `gpc21:/opt/coding/share/mork/ground-fixes/`, the last says ready).

Left here: rock as the ground of crags and mountains is in task/building-plans. On task/rock-border (`ROCK-BORDER.md`) soil round farms and villages on it is reviewed, mended and merged into task/building-plans (3238ec5ba; `gpc21:/opt/coding/share/mork/rock-border/soil-review.md`). The patches at the borders come after it, in 8daa40ea6: built, reviewed, and on the ground with the map's bends (`WORLDGEN_VERSION` 8 then), and the owner chose the medium width on 2026-12-29, `fray` 6 (`WORLDGEN_VERSION` 9). Merged into task/building-plans with that. Then `PLAN.md`'s steps, and hordes on this ground, which mork-core-2 builds from 06b1d4970 on.

Settled by the new zombie: 256 lit zombies near the player take the graphics card 3.1 ms of 4 (p99) on this ground on the reference machine, and the whole frame 6.8 of 14 (`new-ground-d256-night-lit`, 77982174c; 7.5 and 11.2 before).

The drawing stays with milestone/own-art's session and the rest goes to the horde's (the owner, 2026-12-26: "this session should focus 100% on the new looks").

## Evidence
All at 1a69a8ff1, on the build host unless it says otherwise:
- Walking brings no correction: 57.5 m in the real client with 0 corrections, and 71.9 m with 6 digs of 6 landed at a26d3f6e6.
- 2,382 tests of core, server and capi pass, and the client's 20,378 checks.
- What stands on a slope looks so: the feet of others are at most 0.2 cm off at 30° and 3 m/s (the limit is 5 cm), and no height leaps by more than 7.6 cm in a frame (12 cm).
- On the reference machine at dc77ec0c2, by day, from 30 m up, without a flashlight (p99, the limits of D-CBCY4M2MH23FPM7A in brackets): the ground alone takes 1.4 ms of GPU for the terrain (7), 3.1 ms for the whole frame (14) and 0.6 ms a tick (8). With 248 zombies it is 2.4 ms, 5.1 ms and 2.6 ms, and their drawing takes 1.1 ms (4).
- On the reference machine at 34861acd1 (medians of 3 runs, p99, same limits): by day from a player's eyes (`trial-new-ground-eyes`) takes 2.16 ms GPU terrain (7), 3.76 ms GPU frame (14) and 0.61 ms server tick (8). By night with `--hand 1` and 248 hunting zombies (`new-ground-d256-night-lit`, 49–79 beamed, 0 beamed-left-out) takes 2.19 ms GPU terrain (7), 7.71 ms GPU actors (4 — over limit: zombies close to 0.25 m and fill ~85–90% of the screen at LOD 0, early-Z hiding terrain behind them), 11.46 ms GPU frame (14), 2.26 ms server tick (8), and 5.00 ms worker `cone-job` (4.87–6.03 ms), vs 6.39 ms `cone-job` (6.16–6.58 ms), 6.62 ms terrain and 2.86 ms actors on main's stepped `crowd-d256-night-near-lit` (`timing/second-times.md`, `timing/eyes.png`, `timing/night-lit.png`).
- That was no full siege: about 160 of the 248 hunted. The rest had turned or strolled off in the five seconds before the player joined, and it isn't the ground: on the build host 4 % stand idle on both grounds when the player joins at once, and 44 % on both after five seconds.
- With main's limb-by-limb light merged in (02880c0f9): all tests of core, server and capi pass, and the client's 22,881 checks. Legs and feet on a slope are lit in a flashlight's beam, where the beam's box had held every filled voxel of a slope as solid: `limbs-slope-night.png`. Reviewed twice and read by the horde's lead; what is left of it stands in "Before main".
- Rock as a country's own ground, on the reference machine at 938814477 against 0124b4c43, one run each, thread CPU of a chunk (`map_chunk::bench`): well inside a country p99 101.49 µs, 102.65 before (at most 2 % dearer was allowed). At a border p99 122.64 µs, 112.21 before, and the mean 66.65 µs, 62.43 before.
- The same at 1af46c6aa, which tells a sliver by its owner's voxel, two runs alike: well inside a country p99 103.54 µs (104.70 allowed) and the mean 57.99 µs, against 101.0 and 56.5 at ee648bd35, two runs. At a border of alike ground p99 112.99 µs, mean 64.33 µs; at one where the ground changes p99 127.53 µs, mean 72.50 µs, max 408 µs.
- The same with the code of 69beab562, which finds a sliver's owner by one walk over what is held and what is not, two runs with 753af099b between them: well inside a country p99 103.76 and 103.70 µs against 103.60, the mean 57.90 and 57.77 against 58.06. A first form that split the generator's own `natural_block` in two cost 9 % of the mean (p99 108.22) and was not kept.
- Soil round farms and villages on rock, on the reference machine at fb64993a4 against 982232cd7 with the same bench, one run each, p99 (mean) of a chunk in µs: well inside a country 103.60 (57.26), 103.51 (59.70) before; at a border of alike ground 112.63 (63.83), 113.03 (66.01); where the ground changes 129.45 (73.80), 128.73 (75.22); at the edge of a place on rock 151.11 (101.96), 145.22 (97.06); on a walk through many countries 114.55 (60.28), 115.39 (62.51). The means of places the change does not touch moved by 2 to 4 % between the runs, so only the place's edge says something. The gate passed at fb64993a4, 3,197 tests. Pictures: `gpc21:/opt/coding/share/mork/rock-border/soil.md`.
- Patches where rock meets grass, `fray` 6, on the reference machine at 8daa40ea6 against the soil at fb64993a4, two runs that agree to 0.4 %, p99 (mean) in µs, the first run's: well inside a country 101.37 (56.95), 103.60 (57.26) before; at a border of alike ground 118.94 (64.23), 112.63 (63.83); where the ground changes 136.07 (75.82), 129.45 (73.80); at the edge of a place on rock 152.32 (101.84), 151.11 (101.96); on a walk through many countries 114.69 (60.24), 114.55 (60.28). The gate passed at 8daa40ea6, 3,202 tests.
- A sliver was told by a road or a tunnel at its own place where its owner's chunk was not held, on task/building-plans too (fddbd941b, read in the code, not run). On content's map (seed 1618033988749, 576 squares) that shows only round tunnels: 19 slivers, 3 of them over a chunk's border, drawn as the country's surface and not as rock. None at a road's edge or beside a building, as both lie on level ground.
- Found beside it, not mended: the headless client never tells the core where its player is (`visit_look_from`, which only `window_main.c` calls), so it holds the chunks round `visit_centre`. On a map whose start lies elsewhere its player has no ground round it and `--break-every` asks for nothing. With the one call in `headless_main.c`'s loop it digs (tried 2026-12-27). It would change what every headless run holds and measures. It is B-465AZOBX6NWB6ERN.
- Pictures, reports and reviews: `gpc21:/opt/coding/share/mork/new-ground/`; the logs of the timing are in `timing/` there.
- A chunk with a house costs a tick 147, not 172 (92e48552b), since a house's voxels are worked out a column at a time (a541c7d10): 84.9 and 84.4 µs at the median in two builds on the reference machine, 129.5 before. There at c9f7bc882 `herd_unfold::bench` passes (cold streets p99 0.353 ms of 0.5 a tick) and `far_turns::bench` too (hunters in a wood 0.792 ms of 1.0, the dearest with the cap on). Merge by merge: `gpc21:/opt/coding/share/mork/new-ground/timing/house-chunk.md`.
- The mild tests that the reviews had listed are firmer or shown to be right (task/firm-tests, merged 2026-12-28): each was seen red with its fault planted, but for a jump off a refilled pit, for which none was planted. All 3,395 tests pass on the measured view. Reviewed by astra: two medium and four low findings, all mended and checked (`gpc21:/opt/coding/share/mork/briefs/firm-tests-result.md`).
- The view the game ships with (128 by 96 m), reference machine, three runs each at 6f79981de's code, p99: the ground takes 1.48 to 1.49 ms of 7 along the horizon and 3.84 to 3.87 in the wood by night with a flashlight, the whole picture 3.2 and 7.7 of 14; the old ground 5.50 to 5.56 with four words a quad (`gpc21:/opt/coding/share/mork/new-ground/timing/shipped-view.md`).
- A chase, 248 zombies after one player who runs 24 m over a border of squares and back for a minute (`harness run chase`), reference machine at 155b0cca6, three runs, p99: the tick 3.5 to 3.6 ms of 8, the ground 2.5 of 7, the whole picture 9.6 to 9.7 of 14, the client's frame 2.6 to 2.8 of 8. On the ground before: 2.1 to 2.2, 5.2, 12.2 to 12.3 and 2.3 to 2.4. The zombies take 6.3 ms of their 4 on both. Rules written first, and six earlier runs void by them (`gpc21:/opt/coding/share/mork/new-ground/timing/chase.md`).
- Pinholes (fe9c12e6c, cf1358760): 64 views of open ground at 5120 by 2880 show 0 single clear pixels on the reference machine, 17 before, and 0 with the software driver, 24 before. 120 patches of 32 m with houses hold 0 corners on an unsplit edge, 41 before, and 0 with 8 holes dug in each, 42 before. Reference machine, two visits a side, mean of the ground's GPU time in ms: open ground 1.45 (1.45 before), town street 3.32 (3.34 and 3.41), town street walked 3.29 (3.29), lit porch 5.59 and 5.63 (5.67 and 5.70). The mesher's street bench: 66,186 quads as before, mean 349 and 344 µs (354 and 353). `gpc21:/opt/coding/share/mork/terrain-pinholes/new-ground/`.

## Harvest
- [x] perf: what the ground costs in play on the reference machine, beside today's, before anything of it comes to main: a player's eyes, a flashlight at night, a full siege and a chase are timed, and each holds its limit but for the zombies' own share at arm's length (B-P7NVUMM65PAO6QLC). Figures under Evidence
