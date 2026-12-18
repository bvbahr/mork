---
created: 2026-12-18
---

# B-F434MMVXT7NJIEVO Tighten the pack course to the strict spacing rule

## Why
The pack course prints the share the strict rule would count (a pair is exempt only while both members are in the door zone, spacing held elsewhere; the asserted rule exempts it while either is) beside the asserted one, so the owner can tighten to it on a measurement with no new build. At flow's close the strict rule's worst pair stands at 0.036 on the shipped setting and at 0.062 or under in every cell of the squeeze 1 to 3 by weight 3 to 6 sweep, against the 0.10 asserted, and the owner has played the pack and ruled it plays as described. Tightening makes the course grade nearer to what the owner said (spacing held except at the door) and not to the mechanism.

## Done-when
- `server/src/sim/pack.rs` asserts the strict rule's share at most 0.10 in place of, or beside, the adopted rule's, and the criterion's wording in the course's doc follows.
- The sweep's cells that passed still pass, or the rows that do not are named with the push setting that does.

## Notes
refs: server/src/sim/pack.rs
