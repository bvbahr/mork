---
created: 2026-12-23
---

# B-WAZSORG7IHA6SOJE A body told of on the floor stops being carried before its next word is due

## Why
`carry_ms` is 250 and an actor on the told set's floor is told every 500 ms, so such an actor walks for half the time and stands for the other half, unless its words come between turns.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
- From task/remote-slide. Look first at how often it shows since told-close tells near players and close hunters more often. `capi/src/remotes.rs#tell`, D-KCYC5KS6ADOPLJ67, D-PLHL4VJV6T22U665.
- A longer carry overshoots an actor that stopped, which the owner would judge.
- From task/landing-dip (2026-12-24), read from the code and not tested: the carry does not end at carry_ms either. `core/src/actors/table.rs#pump` adds every body's velocity after `Remotes::advance` eased it, so a silent walker settles velocity / blend_per_s past the carried goal, 0.33 m at 4 m/s, maybe into a wall, against what `core/src/content/client.rs` says of carry_ms. While the goal still moves, that same addition is what keeps the body from lagging behind it.
