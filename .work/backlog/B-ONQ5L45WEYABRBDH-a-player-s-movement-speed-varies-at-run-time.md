---
created: 2026-12-08
---

# B-ONQ5L45WEYABRBDH A player's movement speed varies at run time

## Why
The owner (2026-12-08, avatar sheet): the actual speed must be tunable, for example starting lower and growing by skill. Today walk_speed is a per-kind content value, the same for every actor of the kind.

## Notes
Needs a per-actor speed in the sim, fed from the kind's value and modifiers, replicated or derived so others' gait paces with it; the doll's clips are paced by distance, so the animation follows any speed. Belongs with progression or skills, not before.
