---
created: 2026-12-05
---

# B-KNPYPSBAFAV4TXTJ Give the held volume room above and below, so a vertical step back fetches nothing

## Why
A player who steps back and forth across a chunk border up or down, on a hill or a stair, makes the client let go and fetch again a slab of chunks each time: the session keeps a ring of chunks beyond the view distance on the ground only (core/src/content/reach.rs#KEPT_RING_METRES).

## Notes
perf. fit derived the slots and pages from the view distance and gave it the ring on the ground; a ring above and below does not fit MAX_SLOTS at the shipped view distance, and KEPT_RING_METRES's comment holds that vertical crossings are too seldom to pay for it. Measure how often a walk over hills swaps a slab on the reference machine, then either raise MAX_SLOTS (the workers' queues are sized by it) or settle that the comment is right and drop this.
