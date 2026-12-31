---
created: 2026-12-31
---

# B-M6S6HCWVKPD7GPQX The siege's own group of the load scenario panics when run by its name

## Why
`MORK_WORLD_ALONE=b256`, the tick of a horde bashing walls (`server/tests/world.rs`, `support/world/besieged.rs`), panics while it raises its hunters: "site 0 has ground for only 0 hunters". Seen on 2026-12-31 on main's binary with the base set (deb19), and with the branch task/load-on-facets on the new ground (gpc21). The group runs only by its name, so neither the gate nor CI tells of it. `r256.besieged`, by the same raising, runs to its end. The cause isn't found; an early look had the hunters' lines of sight end in the wood layer, so that none sees its prey through the glass.

## Done-when
- The cause is named, and the group raises its hunters and is judged when run by its name
- Or the group goes, if `r256.besieged` and the siege's bench already hold all that it judged

## Notes
- Which commit broke it isn't known; the siege's walls changed in ed42605da (which walls hold against ordinary zombies) and its raising in d8aeb9d69.
