---
status: accepted
importance: structural
date: 2026-12-26
read_if:
  - you change what blocks or pieces can be broken, or how tough one is
  - you add a block or a piece to the base game
  - you add an AI behaviour or make enemies smarter
refs:
  - core/src/build.rs
  - server/src/sim/bashing.rs
supersedes:
  - D-T5XZ24HUDQ6WR2KP
---

# D-SZX7757CNX3HFAQY In deadvox a block holds against whoever is not strong enough for it, and an ordinary zombie breaks wood and not brick

## Context
deadvox let every actor break everything, so that no base was ever safe and a siege came down to what a hit costs. Played, that took the worth out of what a wall is made of. The owner, 2026-12-25: "brick walls damage resistance should be high enough that ordinary zombies can't break it. Wooden walls should have just low enough for ordinary zombies to break it".

## Decision
- A block gives way to whoever hits harder than its threshold, and holds against everyone else for good. In deadvox an ordinary zombie gets through wood, glass, earth, lamps and ladders, and not through brick, concrete or stone.
- A player still takes any block away, and what they place is wood.
- Its enemies stay dumb: they wander until they notice a player, and then the horde's zombie walks straight at them (D-4CAVBY52XNUR55NB). A smarter stalker is far-future work.
- These are deadvox's rules, not requirements on another game.

## Why
- What a wall is made of becomes a choice with a consequence, and leaves room for kinds strong enough for brick.
- Concrete and stone hold too because both were harder than brick before: a wall that is harder and yet falls first would be a riddle.
- Players place wood because there is one block to place. Nothing is balanced around it: placing at will is a playtest tool (D-NVOJ2FN3W5UURZRF).
- Dumb enemies are cheaper and scarier in numbers.

## Consequences
- A floor of concrete can no longer be broken from under a player, which every building has today. Floors that give way are for slice/buildings to lay.
- A pack at a wall that holds gives up as it does anywhere it no longer sees or hears a player, since only a hit that does damage keeps it going.
- A new block of the base set has to be put on one side or the other: a content test names them all.
