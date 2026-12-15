---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you add death, respawn or a character's end
  - you store, save or expire dead bodies
  - you place a new character in the world
refs:
---

# D-HQ4LCC5R2F3YULII Death is permanent: the player respawns as a freshie in a freshie zone, and a body stays while its chunk is held, then 10 minutes

## Context
B-W4TQ5CVEYA62KRNH asked when to settle permadeath against respawn and whether a body stays in the world. The owner settled it now (sheet drive-calls/2026-12-15-horde-and-backlog.ask.json, bl-w4tq): "permadeath=yes; after death you respawn as a freshie in the freshie-zone(s); a dead body stays as long it's inside a player's held chunk; if not: 10 minutes".

## Decision
- Death is permanent: a character that dies is gone.
- The player comes back as a new character, a freshie, in a freshie zone. A world has one or more, placed by content.
- A dead character's body is world state. It stays while its chunk is held for a player; once no player holds its chunk, it stays 10 minutes more and then goes. The 10 minutes are a content value.
- Provisional, awaiting the owner (drive-calls/2026-12-16-followups): the clock the 10 minutes run on, whether the body keeps the character's items, and whether a zombie's corpse follows the same lifetime.

## Why
- The player goes on in the shared world while the character ends: the freshie start is a new character, not the old one restored.
- Freshie zones give every new start a known place chosen by the world's content, not wherever the last character fell.
- A body never vanishes while a player can be near it. The bound after that keeps bodies nobody is near from filling the save.

## Consequences
- The character record (D-PGXHPDFUMPM7NPDX) ends at death and a new one starts at the respawn.
