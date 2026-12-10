---
created: 2026-12-10
---

# B-FTZBBZF4TODASCPB A corner grid of carried light, four reads a light, for when a judged scene has many carriers

## Why
The shader blend of carried light (D-POPK6KKQKG2YHS3Z) reads nine grid voxels a light where main read four. On the reference machine, seven carriers in view put terrain's p99 at 6.98 and 7.10 ms against its 7 ms budget (main 6.02 and 6.08); one carrier costs nothing measurable. The owner chose to ship the blend over this, so it waits for a judged scene with many carriers.

A corner grid would have the light job publish each light's corner levels, so the shader reads four values a light as main did; terrain is expected back near main's 6.0 ms. Its cost: 28,276 to 30,887 bytes a carried light, +244 KB of session block and +162 KB on the GPU; changes to the light job, the actor shader, and the merge and never-darker tests; and a spill of up to one voxel at slab edges, to be shot for the owner before it merges. The design is in task/night-tune's DESIGN.md, option A (dig U-C6Q227MPER5U6YTO).

## Notes
TODO
