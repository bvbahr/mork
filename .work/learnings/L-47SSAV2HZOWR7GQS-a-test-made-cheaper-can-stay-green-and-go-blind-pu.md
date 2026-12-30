---
date: 2026-12-26
read_if:
  - you make a test cheaper or smaller
refs:
  - server/src/sim.rs#Arena
---

# L-47SSAV2HZOWR7GQS A test made cheaper can stay green and go blind: put its fault back in by hand

## Observation
Three tests stayed green and lost their purpose when the suite was made faster, though every case and assertion was still there. One came to judge a copy of the sum that only the tests used. One changed the seed and the world at a chunk that neither alters. One checked what is shown when the actor table refuses a kind, with no actor table loaded. The author, the lead and 2,430 green tests all missed it; a reviewer who asked of each test what fault it would still catch found all three.

## Why it matters
Green after such a change says that the test runs, not that it tests. Putting the fault back in by hand, once for each test that was changed, shows it at little cost. Put in one fault at a time: two together prove only the test that caught one of them. On faceted ground the test of a fall onto a single voxel stayed green with its own fault, and a second one put in beside it had hidden that.
