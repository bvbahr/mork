---
created: 2026-12-25
---

# B-RHH4NYZRVQJAPZZH A road needs a surface and an edge of its own

## Why
The road surface is a material of half-metre voxels while the ground is drawn in facets of 2 m, so in the map trial a road's edge ran like a saw. The owner walked it on 2026-12-24.

## Done-when
- A road's surface and its edge read as laid by people, at eye height and from a car, for each kind of road
- The edge costs no more than its part of terrain's GPU budget, measured on the reference machine

## Notes
Part of the look (milestone/own-art), on the new ground only. slice/faceted-ground, DESIGN-map.md, "What the generator has to do", point 7.

Still so on main with the new ground (d8aeb9d69). A proposal from the coder of the banks, not checked by anyone: keep the cells at a road's edge whole and clip their facets along the road's true line, its distance from the middle less half its width. It should cost the mesher little and leave fewer faces than the half-metre steps do.
