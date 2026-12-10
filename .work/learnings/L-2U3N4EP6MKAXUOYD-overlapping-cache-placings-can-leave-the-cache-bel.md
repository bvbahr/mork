---
date: 2026-12-10
read_if:
  - you test or change the content cache's pruning
refs:
  - core/src/content/cache.rs
---

# L-2U3N4EP6MKAXUOYD Overlapping cache placings can leave the cache below its bound as well as above

## Observation
Placings that overlap may each let go of entries the other's scan counted, so the count after them can fall below the bound as well as rise above it. From task/content-cache (U-5WU43LBYFG2INPNX).

## Why it matters
Only the upper side is the design's guarantee (strict for a placing alone, eventual when placings overlap). A test asserting an exact count after concurrent placings would be wrong; the tests hold the upper side only.
