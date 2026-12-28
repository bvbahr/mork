---
created: 2026-12-28
---

# B-MC76G5UKOYJVTTM3 After a leap over a whole view the client asks again for refused ground only once the old ground is gone

## Why
A pump may change `held_changes` chunks (128), and since client-squares' step 4a following the view and letting go of what left its squares share them, following first. When the view leaps over its whole width, following spends all of it: the store is full, so it lets one old chunk go for each new one. The walk after the look (`core/src/replica.rs#after_look`) then stands at the first leaving chunk until the old ones are gone: 402 pumps at the default view, 6.7 s at 60 frames a second, and 829 at the widest. What else that walk does waits as long: asking again for chunks the server refused as far from the player, and bringing chunks to what the server said. Worked out in a test without a server, 2026-12-28. Nothing in play leaps today; the first respawn or teleport will (`server/src/sim.rs` names it as the first producer of a new placement).

## Done-when
- After a leap over a whole view, chunks refused before the new placement are asked for again within a second, and a pump still changes no more than its limit
- The time until the ground round the player is there after a leap is measured, and the owner has seen it or a figure for it

## Notes
TODO
