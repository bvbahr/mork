---
created: 2026-12-29
---

# B-CV7WXXS56ECWPYQD Zombies see through trunks and rocks

## Why
What a zombie sees is judged by core/src/world/perception.rs, which knows blocks and no plants. So it sees a player through any number of trunks, where a player loses sight of it. In a wood one can't hide behind a pine. The light's box has the same gap; that half is the looks'.

## Done-when
- The owner has said whether trunks hide a player from a zombie, and rocks too
- If yes: a trunk or a rock between the eyes and the whole body hides it, at a price that the horde's tick bears at 256 hunters in the hill wood (`trial-chase-wood`)

## Notes
TODO
