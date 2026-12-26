---
created: 2026-12-16
---

# B-VSGIVGFTQQNB42VU Split mork-core along stable seams so an edit recompiles one part

## Why
mork-core is one compilation unit built at opt-level 2 in every profile (D-RST3TMLDWCF77PJZ), so any edit to it
rebuilds the whole core optimised. Smaller crates along seams that rarely change together (worldgen, meshing, sim)
would let an edit rebuild one part. The owner deferred this out of task/build-speed (U-ZLNYT2QIDBDXD2TN) on
2026-12-16; that task's measurements say how much of an incremental build the core takes.

## Done-when
- A one-line edit in one part of the core rebuilds only that part and its dependants, measured with cargo --timings
- The capi crate still builds one static library per C binary (D-25NNWIRHCCKJBMSL)

## Notes
Perf work: build time.
- 2026-12-26: measure an edit's own rebuild first (cargo --timings, today's profile): 117 s and 88 s are a cold build's, with full debug info. Not before the branches that wait are on main, since each touches the core.
