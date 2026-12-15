---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you add a body ability, climbing, vaulting or a ladder
  - you give bodies collision or let navigation walk on them
  - you add a zombie kind
refs:
  - content/packs/mork.bestiary.ts
---

# D-5QXBUJ72AO4XZ4JQ Zombies climb neither ladders nor walls; zombie corpses are solid, so zombies climb mounds of their dead

## Context
Horde's call 7 proposed that zombie_1 climb ladders but not bare walls. The owner's answer (sheet drive-calls/2026-12-15-horde-and-backlog.ask.json, horde-7): "they do not climb ladders nor walls. At some point some will vault walls. However, their dead bodies has collision and allows for 'climbing' mounds of corpses. This makes it risky for players to simply kill zombies under them".

## Decision
- zombie_1 has no climbing ability: it climbs neither ladders nor walls. A ladder is climbed by a body whose content gives it the ability, as a player's does (D-PEN2IMC2LDAPWBO2's same rules, by ability, not by controller).
- Vaulting walls is a later ability of some zombie kinds, chosen per kind in content.
- Zombie corpses have collision. They are ground an actor can stand on, so zombies climb mounds of their dead.
- Provisional, awaiting the owner (drive-calls/2026-12-16-followups): whether player corpses are solid ground too, and whether zombie corpses share the lifetime of D-HQ4LCC5R2F3YULII.

## Why
- A wall or a ladder keeps a player above plain zombies, so the threat of height comes from what the fight itself builds: every zombie killed below a player raises the ground the rest climb. Killing from above is a risk a player takes knowingly, not a safe trick.
- Climbing zombies change how safe a base is; vaulting by some kinds keeps that a content choice made per kind.

## Consequences
- Corpses change walkable ground as an edit does, so navigation replans when one lands or goes, and a corpse's lifetime bounds how long a mound stands.
- Horde's pursuers never route up a ladder; corpses and their mounds come with death, in survival-loop.
