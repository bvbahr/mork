---
phase: execute
parent: U-45X757YODQ7ARBVM
owner:
  - BR
  - claude
created: 2026-12-15
success_criteria:
  - '`content/local/client.ts` sets `world.actors` to 0, and ordinary play stands no client-only crowd'
  - every scenario, bench and test that relied on ordinary play's three mobs sets its own count or is changed to need none, and `mise run check`, `mise run analysis` and `mise run test` pass
  - the content docs and comments that describe ordinary play's crowd say why it has none
---

# task/play-crowd-zero

## Purpose
Ordinary play shows only the server's mobs: the owner chose zero client-only crowd mobs, so a player never meets a mob that the server knows nothing of and that never hunts.

## Scope
In: the client content's `world.actors`, whatever depended on ordinary play's crowd (scenarios, shots, tests), and the docs that describe it.
Out: the crowd bench and the actors trial, which set their own counts; the server's mobs.

## Context & constraints
The crowd path stays: benches and trials still stand crowds (D-SMS3YQGY5HXLLELU). With zero actors, the client's crowd must be empty, and an empty crowd is not timed as scripted (fa2c05bd, `Crowd::is_empty`).

### Origin
Promoted from backlog: B-VLZ5LCHCK444K56M Should ordinary play keep its three client-only crowd mobs?

### Why
Ordinary play stands three client-only mobs around the player: the client content's `world.actors: 3` (`content/local/client.ts`), which the window client (`client/src/window_main.c`, through `actors_scene_init`) has the core stand as a scripted crowd (`mork_core_crowd_stand`, D-SMS3YQGY5HXLLELU). They are the client's own and the server knows nothing of them, while the server now spawns real mobs (the zombie slice), so a player may meet both kinds side by side and only one of them hunts.

### Notes
- owner (review57 sheet, 2026-12-15): zero.

## Next
Code it: set `world.actors` to 0, then find and fix what relied on the three mobs.

## Evidence

## Harvest

## Log
- 2026-12-15 initialized
- 2026-12-15 phase initialize → execute
