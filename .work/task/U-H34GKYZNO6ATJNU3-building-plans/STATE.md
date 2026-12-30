---
phase: execute
parent: U-TGB6SMWI4JWUHT5V
owner:
  - BR
  - claude
created: 2026-12-25
success_criteria:
  - One source in content describes every building of the first set whole, and the loader, the checks and every count read that source and nothing else
  - Each check of a plan has an example that it refuses, naming the plan, the variant and the spot
  - Stairs, hatches, ladders and ways out are walked both ways by the step the game uses, for the player and for the zombie
---

# task/building-plans

## Purpose
Give buildings one source that content writes and everything else reads. The first try had two, an example in the design and a program that counted, and they described different houses.

## Scope
In:
- the format, settled on five whole plans and not on an excerpt: storeys, stairs and their openings, doors with hinge and open leaf, ladders with their side, slab, foundation, roof, bulkhead, stretch, looks
- the loader and its checks, with an example that each one refuses
- putting the five plans into `task/playable-ground`'s `ground.rs` once Line A (A1–A4) lands (Commit 5)
- the counting program on the same source: ways through, far cells, faces, pages (Before main, Commit 6)

Out:
- operable doors (`slice/doors`; doorways stand open in the first playable version)
- covers and slanted-roof blocks laid over the stepped pitched roofs (`task/roof-shape` follow-up)

## Context & constraints
- What is settled is in slice/buildings' DESIGN.md: drawn plans, the order of stretch, mirror and turn, the rules for far cells.
- A mod adds its own plan by the same format, and load names what is wrong with it.
- Full faceted-ground stooping-zombie traversal awaits `task/moving-zombie` and exterior entrance steps (`slice/buildings` §3); basic exterior entrance reachability from natural ground is tested in Commit 5.
- The owner has walked in it, 2026-12-26 (sheet new-looks, drive-calls/2026-12-26-new-looks on the shelf): no to the buildings as they are. "they're OK demo stuff, but they're a far cry from the study spike's visuals". The measure is the study's pictures: roof, porch, frames, shutters and chimney caps, which gave most of the outline there, are missing here.
  - A tall block's roof stays breakable, with the ladder and wooden deck as built (DESIGN.md, section 9, is settled).

## Next
**All of this is on main** (d8aeb9d69, 2026-12-30), squashed with the new ground, so `task/building-plans` shares no history with it: new work starts from main. The five plans' houses stand there as they were, without the new roof and trim; the finished house goes to main with the new light (D-T6FSI57Y5MLYEZMS). New buildings are built and judged on the set `new-ground`: the base set keeps the old ground until task/base-on-facets (U-TFPB65PGNLOFQHSQ) changes it over.

**The tests of meshes, ground and cone are cheaper** (2026-12-29, task/mesh-test-time at 066e77e8c, 3,630 tests on its gate): about 24 test-seconds less on deb19 with every case and bound kept. Its shipped code gives the same results in fewer steps (`ground.rs`, `depth.rs`, `derive.rs`, `light.rs`, `cone.rs`, `shapes.rs`) and is for the overarching review to read. Three faults in how ground is lit turn no test red, before or after; they are in the backlog.

**The window's pass is held to 2.5 ms** (2026-12-29, task/window-limit; the owner's `two-and-a-half`, D-CBCY4M2MH23FPM7A): `town-street-walk-1080` draws the town's street in a 1920x1080 window over a 1280x720 world and took 2.05 ms on the reference machine, whose desktop leaves 1029 of the lines; with all of them it was 2.14. Runs in a small window are held to the same limit and say what they took beside 1.5 ms, which fails nothing.

**The new ground's pinholes are closed** (2026-12-29, task/pinhole-views at b97361fd0, 3,613 tests on its gate): 64 views on the reference machine show 0 single clear pixels where 17 were, and no drawing time was lost. The cure is `precise` on the terrain's place of a vertex (L-4LKTGRQ2O4SOC6AS) and a cut face that no longer leaves out an empty triangle. Six pairs of triangles folded flat by rounding are left as they are: they show no hole and cost nothing to speak of. No Windows driver has compiled the shader yet.

**The new zombie is the game's** (2026-12-29, task/zombie-in-game; the owner's yes of 2026-12-26; still the dummy, not the designed model). Its crowd takes 2.9 ms of the actors' 4 by night at arm's length and 2.3 in the chase, where the shambler took 9.1 and 6.3: a kind of at most 1,000 vertices is drawn depth first (`world.actor_depth_first_vertices`). It is 1.48 m high, so it gets through an opening of 1.5 m, and its first blow lands 0.05 s sooner; blows stay a second apart. Its crowds without routes come to rest, and the tests of that take its body from the content. With routes they don't (B-R26GV5AF67JAVZI2). Figures: task/moving-zombie's Evidence.

The five plans stand in the new world with the walls' finish, and the trees and boulders of `task/woods-and-rocks` with them. That branch's new look of damage is in since b9e422be5 (its tip aedafa6b6), and main as of 1ed47323d since 77984e69f. Slanted blocks, posts and panels (`task/roof-shape`'s step 1a, up to 5f4e76849) are in since 1909c78e9, with the town street's timed runs; step 1c (06b585c8e) draws them slanted. Step 1d's first part, a porch and a chimney as blocks from the plan's words, is in since f62ff9f00, on `trial-slate-house` only, so the five plans' houses stand as before. Its second part is in since c1ffda064: the study's trim on that same house, drawn first so that it hides what is behind it, and held to its light by the check. A flashlight is under its 7 ms on such a wall and on the porch since c80079f1c (`task/beam-table`, D-MWGTGN6IT2ARCEVZ); two at once at the porch take 7.6, which the owner lets stay while the whole picture holds its 14 ms (2026-12-29, D-CBCY4M2MH23FPM7A); a friend's from far behind (7.02) and the overhang with the body out of sight (8.00) stay over, and the owner is asked about those (B-7F7MUNTXV7CETW2H). Boxes of the beams go ahead of new ground, others' every 250 ms while much waits (D-AHGQ7ATNXARUGNTS). Natural ground is never drawn darker than the sim, under placed and carried lamps alike, since ea229721e (`task/never-darker`, D-SCEBTDIM2QP6WKIN has the prices). The pattern on a finished block is drawn from its name since e5cbb4972 (`task/wall-pattern`), so a new block, ours or a mod's, leaves every other as it was. The door's leaf waits for the owner's answer on the sheet house-door-ridge. Its step 1b, aiming, placing and blows on them, is in since e9704042c (up to f8d8a19a9, the review's findings mended). The light's steps 1 and 2 (`task/air-and-sun`, up to c2195b3f3, the review's six points mended) are in: trees and rocks in the light check, the check's mark in a word beside the brightness, darkened runs that prove only the part they darkened, and GPU timers for each part of a frame. It changes no picture; the new light itself is step 4. A house's voxels are worked out a column at a time (`task/house-columns`, c864dd054): the same voxels, 39 % fewer instructions a chunk, and in `herd_unfold` on the reference machine 129.5 to about 85 µs at p50. One world to walk: `mise run play-new-ground --fresh` (the village lies about 150 m ahead along the road, the town about 1.2 km), `--fresh wood`, `--fresh crags`. No trunk, crown or rock touches a building, and nothing stands within 1.5 m before a door.

1. The owner has chosen the houses' look (D-PYB3BRO67XFTAJRG, 2026-12-27): the study's roof, all of its trim with solid posts and doors, its materials now. The plans need a porch floor, a chimney, gable boards and patches of brick; the trim's models and rules follow the design in `task/roof-shape`. One house is finished first, for the owner to walk through and judge rooms, stairs and exits; the other four wait for that (D-T6FSI57Y5MLYEZMS). The houses go to main together with the light, after the ground.
2. "we should address the landscape colors too" (same sheet): answered on 2026-12-28: rock is sandy, gravel roads are a grey block of their own, and houses stand on `slab_stone`, which keeps today's grey, in since this merge (13f5a9593; the world's version is 8, `task/rock-border` made it 9); grass, dirt and trees are set once, dry, with the new light (D-VXNGHFJ6V2PGBVJN; the palettes are on `trial/landscape-colours` and `trial/rock-mood`). Rock as the ground of crags and mountains is in since ca3f116b8, after their yes the same day (D-NUPQAH6Q7KKYPVIN). The softer border is in since ec06ba07b, at the medium width the owner chose on 2026-12-29 (D-7CIV36DLWE3EOPA4); a tone per facet is what is left of B-FB4OSTBQQISOYV4C. The way to a tall block's roof is settled as built.
3. Before the finished houses go to main: the frame, chunk and load times with the finish on all five plans, in the town's street by day and by night.

Known and left for later: from about 85 m the pale windows of a plastered house nearly blend into its wall; on level ground the slab's grey edge shows between grass and wall; the foot shows inside too, since an outer wall is one block thick; `finish` keeps corners of unevenly lit faces straight, so a seam beside a window can be straight while its neighbours slant.

## Evidence
- Shelf deliverables (`gpc21:/opt/coding/share/mork/building-plans`, http://10.11.1.21:8765/_/s/gnpcercsjq): `types.ts` (`MAX_STRETCH_BANDS_PER_AXIS = 2`), `buildings.ts`, `buildings.json` (**35,114 B** pretty as `tools/content` writes it; 16,042 B compact-equiv *counted*; full 8-file base payload **44,266 B** on this branch / **49,340 B** with `worldgen.map` < 65,536 B quarter-cap), **8** to-scale architectural SVGs + PNGs (`hut`, `house-loft`, `house-two-storey`, `barn`, `shop`, `block-3-storey`, `block-4-storey`, `block-5-storey`), `counts-report.txt`, and `report.md`.
- Load validation (`gpc21:/scratch/agent1/mork/building-plans/target/release/building-plans-tool`): 176/176 seed variants validated with 0 errors (`211.17 ms` *measured* unoptimized prototype; `CompiledLibrary::compile` `66.4 µs` *measured*, `9,156 B` *counted*); 17/17 existing single-fault negative fixtures caught without changing failure reason, plus N18–N20 specified in `PLAN.md` Commit 3 (third stretch band, broken stair flight with working alternate, odd pitched-roof lowest course).
- Bit-for-bit expansion & real voxel-step traversal (`mork_core::movement::step @ 30 Hz`, `50.8 ms` *measured*): `CompiledLibrary::fill_chunk == ExpandedVariant::voxel_at` across 50 seed builds; **4,448/4,448** walks PASS (3,744 isolated doorways + 144 gates + 540 stairs + 20 ladder+hatch UP/step-off/return/DOWN, player + upright + stooping `0.7×1.48 m`, aligned `[0,0,0]` & chunk-seam `[14,0,14]`).
- `Mesher` counts (`counts-report.txt`, *counted*): 376–6,446 vox, 844–11,786 fine quads, 16–228 pages, 0–23 doorways (+2 Barn gates), `F1Fill = 0` on all 10 layouts, `F1Strp` `0..130` today → `0` under outer-half rule, `F2Wrng` `4..46`.
- Note on prototype tool (`U-H34GKYZNO6ATJNU3-tool/src/main.rs` lines 1–275): the prebuilt binary imports `mod draw;` without calling it, so the 8 updated SVGs/PNGs were rendered directly from `buildings.json` via `/scratch/agent1/mork/building-plans/U-H34GKYZNO6ATJNU3-draw.mjs` + headless Chromium and visually inspected.
- The road at the start by day at eye height, 128 m view, on the reference machine (`frame-unsynced trial-new-ground-eyes`, c5ea33d76, 2026-12-26): GPU p99 3.8 of 14 ms, terrain and shadows 2.2 of 7 ms, CPU p99 0.78 of 8 ms. The view holds a house or two far off and 3 trees: it shows that the open road stays cheap, and says nothing of a street between houses.

## Harvest
- [ ] decision: update `slice/buildings/DESIGN.md` §1 window breach note for `task/walls-that-hold` (windows in brick/concrete walls use wood sills `dy=0..1`; standing escape requires breaking the wood sill as well as glass).
- [ ] decision: keep loot `worth` in server-local content (`server.json`), never in shared `buildings.json` (`D-FM5HROUS7T3JWQNK`).
- [ ] decision: pitched roofs build in steps of ordinary blocks in the first playable version and keep their lowest course at an even world height (`(oy + lowest_course_y) % 2 == 0`, with odd `overhang = 1` on 1:1 roofs) so future slanted blocks laid over the same steps align with 1 m coarse slope detection (`/opt/coding/share/mork/roof-shape/report.md`, `06-far-offset.png`).
- [ ] perf: measure integrated `ground.rs` chunk generation (`BuiltSquare` + `ChunkBuildings` + per-voxel `RampMode::Off` overrides) and printed `SharedContent` load validation time on quiet `deb19.lan` / reference machine before main (Commit 8), rather than extrapolating from legacy `worldgen.rs`.
