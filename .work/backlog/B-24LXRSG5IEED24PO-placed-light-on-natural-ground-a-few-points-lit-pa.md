---
created: 2026-12-29
---

# B-24LXRSG5IEED24PO Placed light on natural ground: a few points lit past the sim's light, and steps past 3 levels

## Why
Since `task/never-darker` no natural ground is drawn darker than the sim's light of a standing lamp. The price is that a few points are drawn brighter, or with a step, where the sim has none. It was taken with open eyes: darker is never allowed, brighter is (D-DN5S2O3ILYK6OQWP).

Over 3,000 random scenes a side of floors, roofs, walls, holes and tunnels on natural ground, share of the points (largest in levels); the decision has a second sweep of 800 a side, with like shares:

| | slopes, before | slopes, now | leans out, before | leans out, now |
|---|---|---|---|---|
| lit a level or more, none within a voxel | 0.018% (8.5) | 0.179% (5.0) | 0.116% (12.0) | 0.160% (11.0) |
| of these: light within 6 open steps | 0.017% | 0.177% | 0.104% | 0.154% |
| 7 to 16 open steps round | 0.0008% | 0.0023% | 0.0115% | 0.0056% |
| only through something solid | 0.00001% | 0 | 0 | 0 |

So it is the soft light reaching a second voxel in the open, not a leak. The commonest shape of the long way round is the end of a roof one voxel over a slope, with a lamp on top.

Steps past 3 levels: 0.0002% to 0.0013% of neighbouring points on slopes and 0.0002% to 0.0043% on ground that leans out (800 scenes a side).

## Done-when
- Someone sees one of these in play and minds it; then the shape is a test first

## Notes
- The steps come from each side of a voxel's border taking its own light (`reached` in core/src/world/mesh/facets/ground_light.rs). One light for both sides takes the steps away and lets a lamp shine through a thin crust and past a shut corner: three tests fail.
