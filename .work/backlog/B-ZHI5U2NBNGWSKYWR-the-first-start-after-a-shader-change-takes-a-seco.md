---
created: 2026-12-30
---

# B-ZHI5U2NBNGWSKYWR The first start after a shader change takes a second to its first picture

## Why
The first start after the terrain's shaders changed takes about a second to its first picture, twice the 0.5 s the budget gives (D-CBCY4M2MH23FPM7A). The graphics driver compiles the shaders then, and takes them from its cache at every later start. So a player waits after each update, and a new player at their very first start; and a scenarios run of a branch that changed a shader fails on `first-frame` once.

On the reference machine building the scene took 789 ms in the first run at `98b8785b0` and some 58 ms in later ones. It is not new: first runs of earlier shader changes took 679 to 1,256 ms (`task/beam-walk`).

## Done-when
- What the budget says of a first start is settled: that it counts, or that it is judged with the driver's cache filled
- If it counts: the first start after a shader change holds it on the reference machine. If not: a scenarios run fills the cache before it judges, and says so

## Notes
- Ways not tried: fewer variants of the terrain's program made at start, or making those a first picture does not need after it.
- Found with `task/roof-shape`, 2026-12-30.
