---
created: 2026-12-15
---

# B-RMV4ODXLXYLFTNGH Dead bodies are solid ground: zombies climb mounds of their dead

## Why
Dead bodies have collision, so zombies climb mounds of their dead, and killing zombies standing below is a risk (owner, horde-7, D-5QXBUJ72AO4XZ4JQ). Bodies come with death in survival-loop (D-HQ4LCC5R2F3YULII), after horde, so no horde slice can hold this; horde's walkability graph only has to leave room for ground that bodies make.

## Done-when
- A dead body is solid to every actor's movement, and actors stand on it.
- Navigation counts bodies as walkable ground: a pursuer routes up a mound of bodies to a player above it, and replans when a body lands or goes.
- A scenario piles bodies below a player on a ledge and shows zombies climbing them.

## Notes
- A body's shape for collision (one box, or the pose's), how bodies stack, and what a body's arrival costs the walkability graph and flow fields are this item's design.
- A body's lifetime bounds a mound's (D-HQ4LCC5R2F3YULII).
- For survival-loop's initialize, with B-W4TQ5CVEYA62KRNH.
