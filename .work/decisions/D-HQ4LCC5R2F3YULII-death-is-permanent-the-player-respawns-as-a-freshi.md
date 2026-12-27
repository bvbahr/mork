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
- The 10 minutes run in game time (owner, 2026-12-16, drive-calls/2026-12-16-followups, death-clock = game-time).
- The body keeps the character's items until it is looted or goes (death-inventory = keeps, 2026-12-16).
- Every corpse, a zombie's included, follows this lifetime (corpse-lifetime = same, 2026-12-16).
- Amended by the owner on 2026-12-26 (play-calls, bodies): a game may give its persons' bodies a time of their own,
  players' characters among them. The first game does, and keeps the 10 minutes for its mobs. Where a game says
  nothing, the one lifetime holds for all.

## Why
- The player goes on in the shared world while the character ends: the freshie start is a new character, not the old one restored.
- Freshie zones give every new start a known place chosen by the world's content, not wherever the last character fell.
- A body never vanishes while a player can be near it. The bound after that keeps bodies nobody is near from filling the save.
- Game time is every world clock's (D-ACRGUUGY43XFEXGW), so a body's time stops with the server and a restart neither drops nor renews it.
- A body that keeps the items is something worth going back for, and a risk to whoever loots it.
- One lifetime for every corpse keeps one rule: a mound of zombie corpses (D-5QXBUJ72AO4XZ4JQ) stands as long as any body does.
- In a game with a short day 10 game minutes are well under a minute. There a person's body needs longer, for others to
  find it and for its player to walk back. Mobs don't, and there are far more of them.

## Consequences
- The character record (D-PGXHPDFUMPM7NPDX) ends at death and a new one starts at the respawn.
- The 10 minutes are game minutes, so a body nobody holds goes after 10 / GameTimeFactor real minutes.
