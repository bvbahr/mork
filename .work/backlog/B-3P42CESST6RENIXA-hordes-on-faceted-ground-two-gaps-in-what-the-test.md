---
created: 2026-12-27
---

# B-3P42CESST6RENIXA Hordes on faceted ground: two gaps in what the tests would catch

## Why
Two low findings of the verification of hordes on faceted ground (18ca858d7) were left as they are:
- The house test (`facet_tests.rs`, the walls) finds a spot whose body overlaps a wall column and sees it refused, but drops what the pass itself answered. If every wall's refusal were told as `no_ground` instead of `in_block`, it would pass.
- `worst_faceted_spot_cost` (`server/src/sim/herds/unfold.rs`, tests) looks at offsets 0.4 mm apart. Today's step box gives 144 reads, which its geometry bears out; a changed box could touch one more chunk only between two samples.

## Done-when
- The house test fails when a wall's refusal is counted as `no_ground`.
- The most a spot costs is taken at the offsets where a chunk or a column begins, not from samples.

## Notes
TODO
