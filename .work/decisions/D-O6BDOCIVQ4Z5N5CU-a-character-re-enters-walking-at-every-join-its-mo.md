---
status: accepted
date: 2026-12-15
read_if:
  - changing what a character keeps between sessions
  - a grant that changes while players are away
refs:
  - server/src/characters.rs#state
---

# D-O6BDOCIVQ4Z5N5CU A character re-enters walking at every join; its movement mode is not kept

## Context
A character keeps its position and facing between sessions (`server/src/characters.rs`). With movement modes, its mode at the leave could be kept too.

## Decision
A character re-enters walking at every join; the mode is not part of what a character keeps.

## Why
- The grant can change between sessions (a server moved to the playtest set, an admin list edited); a kept flight would outrun a grant withdrawn meanwhile.
- Every join starts from one known mode, the one every kind has, so the welcome's admissions are the only word on what the player may switch to.

## Consequences
A player who left flying or in noclip comes back walking, and falls if they left in the air. Noclip's rule for leaving it inside blocks (D-U27KAWA2SGFCIHHV) does not reach across a session: the pilot's ask is reset with the placed state at the join, so a player who left in noclip inside blocks comes back walking held fast there, as one built over while away does; standing them on their column at the join is B-W362CNPYXLJNOCTV, the owner's call.
