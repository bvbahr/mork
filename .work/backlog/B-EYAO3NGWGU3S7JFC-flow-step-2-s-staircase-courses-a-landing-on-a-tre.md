---
created: 2026-12-17
---

# B-EYAO3NGWGU3S7JFC Flow step 2's staircase courses: a landing on a tread asserted, and shortest hand routes

## Why
The verification of flow step 2 (U-XFKJDTOISW6S4YUI, astra, 2026-12-17) left two mediums the merge did not wait for, as neither ships wrong behaviour nor breaks a gate: the descent course counts an airborne pass through the staircase's footprint as standing on it, so a pursuer that drops past the stairs to the ground could pass; and two hand routes take detours, so their arrival bounds are looser than the shortest route gives.

## Done-when
- The descent course asserts the pursuer stands on a tread of the staircase before it reaches the ground.
- The drop-within and descent courses' hand routes are the shortest that keep clear of corners, and their bounds are recomputed from them.
- The movement proof's straight and turning two-wide flights climb in all four facings (`server/src/nav/tests/proof.rs`).

## Notes
refs: server/src/sim/staircase.rs, server/src/nav/tests/proof.rs
