---
created: 2026-12-29
---

# B-U6QJJ6FBEUNRDJ4M Far hunters stop at a rock they could jump

## Why
On the new ground a zombie out of a player's sight walks with `step_actor` (`clear_faceted` in server/src/sim/reduced/walk.rs), which never jumps. A rock higher than its step of 0.60 m and lower than its jump stops it there until it is near enough to be stepped in full. The far tier on main doesn't jump either, but main has no rocks. Found by reading, not yet seen in play: a horde on its way may leave some behind at boulders.

## Done-when
- It is known how many of a horde that comes through rocky ground stay behind at a rock they could jump
- If that is more than a few of a hundred, far hunters get past such a rock, within the far tier's cap (`FAR_CAP`)

## Notes
TODO
