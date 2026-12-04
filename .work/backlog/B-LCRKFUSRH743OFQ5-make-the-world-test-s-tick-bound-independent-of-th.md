---
created: 2026-12-04
---

# B-LCRKFUSRH743OFQ5 Make the world test's tick bound independent of the Cargo profile

## Why
TODO: the need or problem, and who has it.

## Notes
server/tests/terrain.rs holds a tick bound only because mork-core is built at opt-level 2 in dev; three clients each with two meshing workers starve the tick thread otherwise. One edit queues 27 mesh jobs. Bound the test by what it owns, or pin its threads.
