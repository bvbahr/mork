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
The five plans stand in the new world with the walls' finish, and the trees and boulders of `task/woods-and-rocks` with them. One world to walk: `mise run play-new-ground --fresh` (the village lies about 150 m ahead along the road, the town about 1.2 km), `--fresh wood`, `--fresh crags`. No trunk, crown or rock touches a building, and nothing stands within 1.5 m before a door.

1. The owner has walked and said no to the look (Context, 2026-12-26). First: how the study's roofs, porches, frames, shutters and chimney caps come onto these plans, with `task/roof-shape`, as pictures from the real client beside the study's; what each costs is measured before it is built for all five. Being made on `trial/study-house` (from `trial/roof-shape`, never merged): the study's farmhouse and the generator's house, each step on its own, since the study's pictures differ from the game's in three things: roof and trim, the blocks' colours, and the light and air (`task/air-and-sun`).
2. One sheet with those pictures and the roofs' form. The way to a tall block's roof is settled as built.
3. With hordes on the new ground (`task/horde-on-facets`, by way of the trees) comes `ChunkStore::land_top`, which reads the stand-in `House` that this branch took out: here a building's floor is `placed.origin[1] - 1`, and a column under the overhang must give the land, or a horde comes out on the eaves. The horde bench's case of cold chunks over a town is then run again, since planned houses cost another amount per chunk.
4. Before main, from `PLAN.md`: the first pass over limits with a review of its own, then the frame, chunk and load times with the finish on. The frame needs a set of its own that stands in a street of the town, by day and by night: `trial-new-ground-eyes` stands 150 m before the village and sees hardly a house. That review also judges the greatest size of shared content, raised to 1 MiB because one plan takes about 8 KB. A test must hold the trees' outlines (`PlantShape::envelope`) to the generated meshes, near and far form: until then a wider branch goes through a wall while every test passes.

Known and left for later: from about 85 m the pale windows of a plastered house nearly blend into its wall; on level ground the slab's grey edge shows between grass and wall; the foot shows inside too, since an outer wall is one block thick; `finish` keeps corners of unevenly lit faces straight, so a seam beside a window can be straight while its neighbours slant.
- Before main, pin the buildings that a square ends up with, on one line with `WORLDGEN_VERSION` (found 2026-12-26 at df45530cd, by reading). The version's only golden (`worldgen.rs`, `worldgen_is_pinned_across_builds`) digests today's world. The map's (`map/tests.rs`, `the_map_is_pinned_across_builds`) digests the lone buildings that a square asks for, but doesn't name the version, so new pins can go in without a new number. What `ground.rs` really places, in settlements and alone (plan, variant, origin, in list order), has no pin at all. milestone/first-game's save names a building by its place in that list (its slice 7), so an unnoticed change would hang goods and claims on another house. Proposed split (to mork-core-2, 2026-12-26): they put the version into the map's own assert, and this branch pins the list that `ground.rs` places, since that code is only here.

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
