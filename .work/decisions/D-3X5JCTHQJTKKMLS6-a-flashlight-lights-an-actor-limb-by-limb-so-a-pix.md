---
status: accepted
importance: structural
date: 2026-12-26
read_if:
  - changing how a flashlight's light on an actor is drawn or checked
  - judging a report that part of a zombie in a beam is dark
refs:
  - core/src/world/light.rs#perceived
  - core/src/replica/check.rs#LightCheck
---

# D-3X5JCTHQJTKKMLS6 A flashlight lights an actor limb by limb, so a pixel may be darker than the sim's light at its own point

## Context
D-DN5S2O3ILYK6OQWP says a picture may show a point brighter than the sim, never darker. A flashlight's beam on an actor was walked for each pixel, which a lit horde cannot afford in its 4 ms (D-CBCY4M2MH23FPM7A). The owner was shown three ways, told that with this one "the head or the trunk can go dark while part of it should still be lit" and that a shadow may lag a frame or two, and chose it.

## Decision
- A flashlight reaches an actor limb by limb: one walk from the lamp to the middle of each part, made on a worker, lights or shades the whole part.
- For a flashlight on an actor the rule is narrower: a pixel is never darker than the sim's light at that point where the walk to the middle of its part is clear.
- Terrain under a flashlight, and the sky's and the torches' light on actors, keep the whole rule.

## Why
- What must stay honest is whether a zombie in the beam is seen at all, and a body of some twenty parts shows that with one part dark. The player's own body is not judged by its picture: the server's perception asks the sim's model, not the parts.
- A walk for each part costs the same however many pixels a zombie fills, so the cost of a horde up close no longer grows with the screen.
- Workers make the walks because the main thread has 3 ms, and eight lamps alone took twice that.

## Consequences
- The check has to know a pixel's part, or it would report every half-lit limb as a fault.
- A record holds for as long as nothing it was made from has changed. Once something has, it is used for two more frames at most and then counts as missing, and the pixels walk for themselves. So a stalled worker costs time on the GPU, never a wrong picture for long.
