---
phase: finalize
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
Review the branch, then merge.

## Evidence
- criterion 1: `content/local/client.ts` sets `world.actors: 0`. A test `ordinary_play_stands_no_client_only_crowd` was seen failing on the unchanged content (3 vs 0), then dropped, as it pinned a moddable content value in code (code is logic, content is moddable): the evidence of the change is the content diff and the green scenarios.
- criterion 2: nothing needed its own count. Every set that draws a crowd-dependent figure already set it: the crowd bench (`trial-actors`, 256) and the sets that inherit `players.ts`, `doll-grounded`, `first-person`, `walkers`, `pitch` and `action` set `actors: 0`, and the glow runs' `actors` pixels are the doll's. The window-play, window-ui and window-smoke scenarios ran green on the sets that inherit the base crowd (window-smoke's "actors: left out" line still holds, as remotes are drawn). `mise run check` (19 s of 60 s), `mise run analysis` (9 s of 60 s) and `timeout 10m mise run test` (92 s of its 151 s budget, unmeasured on the build host) pass. `harness run frame` and `frame-unsynced` under software render pass their frame gates, which the base set's frame runs take through `REPORTED_TIMINGS` with `actors-script` reported and uncounted.
- criterion 3: the comments that called the crowd ordinary play's (`capi/src/crowd.rs`, `capi/src/actors.rs`, `capi/src/ffi.rs`) now say a bench or trial sets it, and the client content says why play has none.
- Squash-merged on main after the lead's review (fixes in 05dab9ca). Merged result: check and analysis pass, suite 95 s of 151. Branch CI 49640439077 green.

## Harvest
- perf: none owed. Ordinary play's frame loses three scripted mobs, and the measured frame runs (`frame`, `frame-unsynced` on the base set) were not taken on the reference machine, so their baselines may move down; the daily scenarios run will show it.

## Log
- 2026-12-15 initialized
- 2026-12-15 phase initialize → execute
- 2026-12-15 world.actors set to 0, a test holding it, crowd comments corrected; check, analysis and test pass
- 2026-12-15 phase execute → finalize
- 2026-12-15 finalize: criteria verified (content 0, window-play/ui/smoke scenarios green, crowd docs say why); nothing to harvest; perf noted in the close
