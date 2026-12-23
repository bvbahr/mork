---
created: 2026-12-23
---

# B-OW25LVGJWRRD7X25 A step_height of exactly one voxel does not climb a ledge from every height

## Why
`Collider::walk` counts the ledges it may climb up to `floor_layer(top - SKIN)`. With `step_height` 0.5 and feet at 0.5 or 1.5, that sum rounds under the next layer, so a body stops at a ledge its content says it can climb; from 1.0 and 2.0 it climbs. The shipped kinds step 0.6 and are not touched, a modder's may be.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- Found by task/slide-rounding (U-3JP2J27SIURVISSZ), older than it, and left as it was there.
