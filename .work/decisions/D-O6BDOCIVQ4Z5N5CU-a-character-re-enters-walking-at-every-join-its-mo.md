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
A player who left flying (or in noclip, once it exists) comes back walking, and falls if they left in the air; noclip's own rule for leaving it inside blocks does not reach across a session.
