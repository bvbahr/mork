---
created: 2026-12-08
---

# B-W4TQ5CVEYA62KRNH Death, respawn and bodies

## Why
The owner settled the rule on 2026-12-15 (D-HQ4LCC5R2F3YULII): permadeath, a respawn as a freshie in a freshie zone, and a dead body that stays while its chunk is held for a player, then 10 minutes. Nothing of it is built; survival-loop's criteria name bodies.

## Done-when
- A character that dies is ended in its record and save (D-PGXHPDFUMPM7NPDX), and the player comes back as a new character in a freshie zone.
- A world's content places one or more freshie zones, and a respawn picks one.
- A dead character's body is world state, saved with its remaining time: it stays while a player holds its chunk, and goes 10 game minutes (content) after the last player stops holding it.
- A body keeps the dead character's items until it is looted or goes.

## Notes
For survival-loop's initialize.
- If a respawn sets the player's facing, the walk must take it again (client/src/walk.h#Walk), as it does once at the join: the eye faces the walk's own facing, reseeded on a placement reset (D-HR6SQVUPUB32GVK5), and the next input would otherwise turn the player back (overarching review 33, finding 1).
- A body is saved with its remaining time, so a restart neither drops nor renews it.
- Ruling (2026-12-15, now, sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): "permadeath=yes; after death you respawn as a freshie in the freshie-zone(s); a dead body stays as long it's inside a player's held chunk; if not: 10 minutes" (D-HQ4LCC5R2F3YULII).
- Settled by the owner (2026-12-16, drive-calls/2026-12-16-followups): the 10 minutes run in game time, as D-ACRGUUGY43XFEXGW writes content rates (death-clock = game-time), and a body keeps the dead character's items (death-inventory = keeps).
- Corpses have collision, so zombies climb mounds of them (D-5QXBUJ72AO4XZ4JQ, B-RMV4ODXLXYLFTNGH). Settled by the owner (2026-12-16): zombie corpses share this lifetime (corpse-lifetime = same), and player corpses are solid too (corpse-collision = same).
