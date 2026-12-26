---
status: accepted
importance: structural
date: 2026-12-26
read_if:
  - you balance walls, sieges, tools or building
  - you add building or crafting, or limit what a player may take or place
  - you weigh how smooth a player's edits are against other work
refs:
  - core/src/build.rs
---

# D-NVOJ2FN3W5UURZRF Taking and placing blocks at will is a playtest tool, and nothing is balanced around it

## Context
Any player can take away any block and place wood wherever they stand. That was built to have edits to test with, and it had begun to serve as a reason: what players place was chosen as wood so that nobody walls themselves in for good, and builds near a loading player were weighed as play. The owner, 2026-12-26, on the walls (sheet drive-calls/2026-12-26-open-questions on the shelf): "the feature that players can remove and place blocks "willy nilly" is a debug thing - it's not a base feature for all players. It's only something sometimes useful during development playtesting - that is to say: we shall not balance anything around it".

## Decision
- Free taking and placing stays as a tool for development and playtests. It is no base feature for all players.
- No number, material, zombie or siege is chosen with it in mind, and no argument rests on what a player could do with it.
- How players change the world in a game of its own is that game's to design, and starts from nothing here.

## Why
A game balanced around a debug tool would be wrong twice: while the tool is there, since nobody is meant to have it, and once it goes, since what was set against it no longer fits.

## Consequences
- What players place is wood because there is one block to place. That it cannot wall anybody in for good is no longer a reason (D-SZX7757CNX3HFAQY).
- What the machinery of edits guarantees stays: they are the server's to judge, are shown at once, are saved, and bashing and digging use the same way in.
- The tick's and the link's budgets for bursts of edits stand for whatever edits a game has, and are judged as such.
