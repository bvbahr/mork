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
Part 1 (format, five whole plans, drawings, load checks + 17 negative fixtures) is published for owner review at http://10.11.1.21:8765/_/s/gnpcercsjq (gpc21:/opt/coding/share/mork/building-plans). Proceeding to Part 2: real-step traversal walks, `Mesher` counts, chunk-gen ratio benchmark, final `DESIGN.md` and `PLAN.md`.

## Evidence
- Part 1 shelf deliverables (`gpc21:/opt/coding/share/mork/building-plans`, http://10.11.1.21:8765/_/s/gnpcercsjq): `types.ts`, `buildings.ts`, `buildings.json` (16,658 bytes compact *counted*), 7 to-scale architectural SVGs + PNGs (`hut`, `house-loft`, `house-two-storey`, `barn`, `shop`, `block-3-storey`, `block-5-storey`), visually inspected, and `checks-report.txt`.
- Load validation prototype (`gpc21:/scratch/agent1/mork/building-plans/U-H34GKYZNO6ATJNU3-tool`): 176/176 seed variants validated with 0 errors in 389.5 ms *measured*; 17/17 single-fault negative fixtures caught by exact check code naming plan, variant and spot.

## Harvest
- [ ] decision: update `slice/buildings/DESIGN.md` §1 window breach note for `task/walls-that-hold` (windows in brick/concrete walls use wood aprons `dy=0..1` so hordes breach in 24/40 blows instead of facing an unbreakable 1 m sill).
- [ ] decision: keep loot `worth` in server-local content (`server.json`), never in shared `buildings.json` (`D-FM5HROUS7T3JWQNK`).
