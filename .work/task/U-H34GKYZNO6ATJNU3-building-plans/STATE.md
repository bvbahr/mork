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
- the counting program on the same source: ways through, far cells, faces, pages
- tested on its own, without a world

Out:
- laying plans in a world: with the new map's generator
- doors in use, covers, and what the roof is made of (task/roof-shape)

## Context & constraints
- What is settled is in slice/buildings' DESIGN.md: drawn plans, the order of stretch, mirror and turn, the rules for far cells.
- A mod adds its own plan by the same format, and load names what is wrong with it.
- The step on facets has no ladders and no step up onto blocks yet (task/facet-body, steps 4b and 5), so the third criterion waits for those.

## Next
Design (`DESIGN.md`), build plan (`PLAN.md`), five whole plans, 7 visually inspected drawings, load checks (17/17 negative fixtures), voxel real-step walks (4,346/4,346), `Mesher` counts, and side-by-side chunk-gen benchmark are complete on branch `task/building-plans`. Ready for design review and owner ruling on the 3 taste/scope questions in `DESIGN.md` §9, then coder kickoff on Commit 1–4 for `task/playable-ground`.

## Evidence
- Shelf deliverables (`gpc21:/opt/coding/share/mork/building-plans`, http://10.11.1.21:8765/_/s/gnpcercsjq): `types.ts`, `buildings.ts`, `buildings.json` (16,658 B compact *counted*), 7 to-scale architectural SVGs + PNGs (`hut`, `house-loft`, `house-two-storey`, `barn`, `shop`, `block-3-storey`, `block-5-storey`), `checks-report.txt`, and `counts-report.txt`.
- Load validation (`gpc21:/scratch/agent1/mork/building-plans/U-H34GKYZNO6ATJNU3-tool`): 176/176 seed variants validated with 0 errors (`201.59 ms` *measured* unoptimized prototype; `CompiledLibrary::compile` `71.5 µs` *measured*); 17/17 single-fault negative fixtures caught by exact code naming plan, variant and spot.
- Bit-for-bit expansion & real voxel-step traversal (`mork_core::movement::step @ 30 Hz`, `52.2 ms` *measured*): `CompiledLibrary::fill_chunk == ExpandedVariant::voxel_at` across 50 seed builds; 4,346/4,346 walks PASS (3,744 isolated doors with solid open leaf + 144 gates + 432 stairs + 26 ladder+hatch UP/step-off/return/DOWN, player + upright + stooping `0.7×1.48 m`, aligned `[0,0,0]` & chunk-seam `[14,0,14]`).
- `Mesher` counts (`counts-report.txt`, *counted*): 376–6,436 vox, 844–11,788 fine quads, 16–229 pages, 0–23 doors (+2 Barn gates), `F1Fill = 0` on all 10 layouts, `F1Strp` `0..130` today → `0` under outer-half rule, `F2Wrng` `4..46`.
- Chunk-gen benchmark (`gpc21`, `--release`, 41 alternating rounds, `loadavg 55.7..66.4`, *measured*): `CompiledLibrary` `9,702 B (9.47 KiB)` *counted*, `PlacedBuilding` `60 B` *counted*; open+lookup miss `73.23 µs` vs today open `75.60 µs` (`0.97x`, passes `<= 1.05x`); pure lookup+fill `7.10 µs/chunk`; conservative post-terrain overlay `81.90 µs` vs today built `69.53 µs` (`1.18x`, disproving naive overlay and proving `task/playable-ground` must skip terrain sampling on `column_mask`).

## Harvest
- [ ] decision: update `slice/buildings/DESIGN.md` §1 window breach note for `task/walls-that-hold` (windows in brick/concrete walls use wood aprons `dy=0..1` so hordes breach in 40 blows instead of facing an unbreakable 1 m sill).
- [ ] decision: keep loot `worth` in server-local content (`server.json`), never in shared `buildings.json` (`D-FM5HROUS7T3JWQNK`).
- [ ] perf: naive post-terrain overlay (`81.90 µs` vs today built `69.53 µs`, `1.18x` on `gpc21`) disproves overlaying after full 3D terrain; `task/playable-ground` must skip terrain sampling inside `column_mask` (pure lookup+fill `7.10 µs/chunk`, open lookup `0.97x`), and load validation must run over compiled `u8` grids (`< 2 ms`) so 632 `mork-server` test processes stay inside the 158 s suite budget; confirm both on quiet measuring host `deb19.lan` / reference machine before main.
