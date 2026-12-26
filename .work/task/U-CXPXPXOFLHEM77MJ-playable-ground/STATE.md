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
The first version is whole and can be played, with main as of 2a5f722e8 in it, so with the smoother turning and the shadows limb by limb: `mise run play-new-ground --fresh` from task/new-ground-draw, `2` for a second player. The owner has played it and it feels right (Context, 2026-12-26). The round of fixes that is left is the aim mark two blocks tall and the ground's material, which follows the block (both on task/ground-fixes at 517bb26c5; astra's review of the material, 2026-12-27, says ready after its fixes, which are being made: subsoil that can come back under rock, the skin at a map square's border, cuts behind glass far away, the cost of the wider look, and audits that would miss these: `gpc21:/opt/coding/share/mork/ground-fixes/ground-rule-review.md`), and then rock as the ground of crags and mountains; `PLAN.md` has the steps after it.

Before that round: main with the hordes that travel (8b04dbba3) and the two mends of the flashlight's shadows comes in as one merge, and the view from a player's eyes and a flashlight at night are timed on the reference machine. Meanwhile the horde's lead writes the ground's height for hordes that come out, from 4b0f6c8d1, and trees and rocks are built on top of 02880c0f9.

After the owner has played it, the drawing stays with milestone/own-art's session and the rest goes to the horde's (the owner, 2026-12-26: "this session should focus 100% on the new looks").

## Evidence
All at 1a69a8ff1, on the build host unless it says otherwise:
- Walking brings no correction: 57.5 m in the real client with 0 corrections, and 71.9 m with 6 digs of 6 landed at a26d3f6e6.
- 2,382 tests of core, server and capi pass, and the client's 20,378 checks.
- What stands on a slope looks so: the feet of others are at most 0.2 cm off at 30° and 3 m/s (the limit is 5 cm), and no height leaps by more than 7.6 cm in a frame (12 cm).
- On the reference machine at dc77ec0c2, by day, from 30 m up, without a flashlight (p99, the limits of D-CBCY4M2MH23FPM7A in brackets): the ground alone takes 1.4 ms of GPU for the terrain (7), 3.1 ms for the whole frame (14) and 0.6 ms a tick (8). With 248 zombies it is 2.4 ms, 5.1 ms and 2.6 ms, and their drawing takes 1.1 ms (4).
- On the reference machine at 34861acd1 (medians of 3 runs, p99, same limits): by day from a player's eyes (`trial-new-ground-eyes`) takes 2.16 ms GPU terrain (7), 3.76 ms GPU frame (14) and 0.61 ms server tick (8). By night with `--hand 1` and 248 hunting zombies (`new-ground-d256-night-lit`, 49–79 beamed, 0 beamed-left-out) takes 2.19 ms GPU terrain (7), 7.71 ms GPU actors (4 — over limit: zombies close to 0.25 m and fill ~85–90% of the screen at LOD 0, early-Z hiding terrain behind them), 11.46 ms GPU frame (14), 2.26 ms server tick (8), and 5.00 ms worker `cone-job` (4.87–6.03 ms), vs 6.39 ms `cone-job` (6.16–6.58 ms), 6.62 ms terrain and 2.86 ms actors on main's stepped `crowd-d256-night-near-lit` (`timing/second-times.md`, `timing/eyes.png`, `timing/night-lit.png`).
- That was no full siege: about 160 of the 248 hunted. The rest had turned or strolled off in the five seconds before the player joined, and it isn't the ground: on the build host 4 % stand idle on both grounds when the player joins at once, and 44 % on both after five seconds.
- With main's limb-by-limb light merged in (02880c0f9): all tests of core, server and capi pass, and the client's 22,881 checks. Legs and feet on a slope are lit in a flashlight's beam, where the beam's box had held every filled voxel of a slope as solid: `limbs-slope-night.png`. Reviewed twice and read by the horde's lead; what is left of it stands in "Before main".
- Pictures, reports and reviews: `gpc21:/opt/coding/share/mork/new-ground/`; the logs of the timing are in `timing/` there.

## Harvest
- [ ] perf: what the ground costs in play on the reference machine, beside today's, before anything of it comes to main. Still to be timed: the view from a player's eyes, a flashlight at night, a full siege and a chase
