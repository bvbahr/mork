---
status: accepted
importance: structural
date: 2026-12-18
read_if:
  - you change what mobs hear, add a noise source or sense, or propagate sound
refs:
  - server/src/hearing.rs#Noise
---

# D-TDBHLMSH64FG3TOK Hearing is a one-tick, server-only straight-line noise from players, and a mob remembers the heard place

## Context
A player's walking, landing and building make noise, and a mob that has lost sight of its player needs a reason to find them again without being told where they are.

## Decision
Noises are made by players only, last one tick, are server-only (in no datagram and no save), and are judged by straight-line distance against a radius from content scaled by the hearer's range. A hunting mob that sees no player takes a noise only from its own target. A wandering mob that hears one starts hunting the nearest noise's player, from where the noise was. A mob remembers the heard place, never the player's later unperceived one.

## Why
- The owner's rulings: unseen-pursuit = last-seen, with "but it will listen to re-acquire", and wander-hears = yes-now (drive-calls/2026-12-16-flow, flow-1b).
- Content gives the radii and the walking speed below which steps are silent, so a mod changes how loud the world is without code (D-KLDRXVXUNT5YLWRL).
- A straight radius is the first rung only: sound over the region graph replaces this one rule (D-ZCXI4AUT53R6AEKI).

## Consequences
- Mobs' own noises, sound played to clients and other senses are separate work (B-YWMVIYMZH6UXAEKA).
