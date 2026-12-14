---
status: accepted
importance: structural
date: 2026-12-04
read_if:
  - worldgen places loot, spawns, containers or anything a client could use
  - you add a seed or change what clients generate
refs:
  - core/src/world/worldgen.rs
---

# D-FM5HROUS7T3JWQNK The world seed is split: a client-visible terrain seed and a server-secret seed

## Context
Clients generate untouched terrain from the seed, so a modified client sees every sealed room and any loot that worldgen places. Splitting the seed is near free now and impossible once worldgen places loot.

## Decision
The world has a terrain seed that clients receive and a server-secret seed for loot, spawns and container contents. Nothing placed from the secret seed is derivable by a client.

## Why
Anything in client-visible worldgen is visible to a modified client.

## Consequences
- Worldgen that runs on clients may place terrain only.
- Loot, spawns and container contents are server-side, and reach a client only as it perceives them.
