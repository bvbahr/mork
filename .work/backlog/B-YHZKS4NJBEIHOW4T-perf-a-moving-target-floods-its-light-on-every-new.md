---
created: 2026-12-12
---

# B-YHZKS4NJBEIHOW4T perf: a moving target floods its light on every new voxel; stagger perception or cache across neighbouring voxels if a moving crowd's hunt nears the tick budget

## Why
Perf. `server/src/mobs.rs#LightCache` caches a target's `BodyLight` per tick and world revision, so when a target moves into a new voxel each perception tick, mob sight re-floods the target's local light volume. Under a moving crowd of targets and hunting mobs, repeated light floods can press the 8 ms server tick budget (`D-CBCY4M2MH23FPM7A`).

## Notes
- Pull when a moving-crowd hunt measurement approaches the tick budget (`D-N7G7P7MV55V2NHX2`).
- Candidates: stagger perception evaluations across ticks, or reuse/cache light flood results across neighbouring voxels while the world revision is unchanged.
