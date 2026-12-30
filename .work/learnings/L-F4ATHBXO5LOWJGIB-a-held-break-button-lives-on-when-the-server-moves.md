---
date: 2026-12-30
read_if:
  - you add a teleport or another way for the server to move a living player
refs:
  - client/src/dig.c#break_held
---

# L-F4ATHBXO5LOWJGIB A held break button lives on when the server moves a living player

## Observation
The break button's hold (`break_held`, `client/src/dig.c`) lives on when the server puts a living player somewhere else. Nothing does that yet.

## Why it matters
Whoever adds a teleport or any other move of a living player has to let go of the button there, or the player goes on striking whatever they land before.
