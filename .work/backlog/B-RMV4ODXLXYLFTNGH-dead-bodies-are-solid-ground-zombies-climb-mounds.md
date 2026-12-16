---
created: 2026-12-15
---

# B-RMV4ODXLXYLFTNGH Corpses are solid ground: zombies climb mounds of the dead

## Why
Zombie corpses have collision, so zombies climb mounds of their dead, and killing zombies standing below is a risk (owner, horde-7, D-5QXBUJ72AO4XZ4JQ). Corpses come with death in survival-loop, after horde, so no horde slice can hold this; horde's walkability graph only has to leave room for ground that corpses make.

## Done-when
- A corpse, a zombie's or a dead player's, is solid to every actor's movement, and actors stand on it.
- Navigation counts corpses as walkable ground: a pursuer routes up a mound of corpses to a player above it, and replans when a corpse lands or goes.
- A scenario piles corpses below a player on a ledge and shows zombies climbing them.

## Notes
- A corpse's shape for collision (one box, or the pose's), how corpses stack, and what a corpse's arrival costs the walkability graph and flow fields are this item's design.
- A corpse's lifetime bounds a mound's.
- Settled by the owner (2026-12-16, drive-calls/2026-12-16-followups): zombie corpses share the dead character's lifetime (corpse-lifetime = same, D-HQ4LCC5R2F3YULII), and player corpses are solid ground too (corpse-collision = same, D-5QXBUJ72AO4XZ4JQ).
- For survival-loop's initialize, with B-W4TQ5CVEYA62KRNH.
