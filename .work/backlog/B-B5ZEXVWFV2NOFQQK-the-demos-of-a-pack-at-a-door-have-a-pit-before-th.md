---
created: 2026-12-26
---

# B-B5ZEXVWFV2NOFQQK The demos of a pack at a door have a pit before the door

## Why
Both tracked demo sets put a pit between the start and the door, and README sends people there. The zombies stick in the pit, so whoever follows README sees nothing of what the demo is for. The owner did.

## Done-when
- README's walk at a door shows a pack going through it, on the ground that is on main by then
- No tracked demo set is left that README does not use

## Notes
- The base land gives no level ground before a building (L-CWE57WA43TW3LTLT), so this waits for the new ground, or uses the stepped ground of `demo-hordes`.
- Tests borrow the names and numbers of both sets (`server/src/sim/pack.rs`, `server/src/sim/doorway.rs`).
