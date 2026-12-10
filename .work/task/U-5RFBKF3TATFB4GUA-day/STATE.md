---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'night''s PLAN.md task 1 (day) done as written: its Changes, Holds and Shown by, each with evidence'
  - CI green on both jobs (linux, windows) on the branch merged with main
  - 'the perf line measured on the reference machine through mise run deploy, before and after, and reported against rob1''s figures (accepting nothing: the reference budget stays the owner''s)'
---

# task/day

## Purpose
Night falls on the server's clock: the first step of night's tracer (night's PLAN.md task 1). A day of phases in
shared content, the game time a closed form of the server's tick, and a client that draws the sky of the newest
server tick it heard.

## Scope
In: core `world::day` (Day, GameTime, Sky), shared `time.json` (game_time_factor 8 in deadvox, the base day),
Welcome's `game_time_at_start_ms`, capi's clock and `MorkView.sky`, the client's sky uniforms for terrain and
actors (level 0 draws black), `day`/`night`/`test-nightfall` sets, scenario tests.
Out: lights and the light-level sim (tasks 2 on), saving the game time (slice 11b).

## Context & constraints
Cornerstones kept: integer, deterministic maths for game time and sky (u128 closed form, thousandths);
static allocation (phases a fixed array of 16, the Day placed in the content block); game-neutral names.
D-DN5S2O3ILYK6OQWP holds: tested in mesh.rs, the pictured light is never darker than the simmed one.

## Next
The lead: review and merge task/day; the owner judges how night looks (the shots below) and the terrain
GPU's rise toward its 7 ms share (perf, below).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Local targeted runs, all green: `mork-core` world::day (7, incl. the pinned base-day table computed
  independently), content (54, time.json refusals, sorting, the file-naming refusal), mesh's
  never-darker-than-the-sim over five skies, protocol golden re-pinned; `mork-capi` sky clock (4);
  content tools identity (tunables move the full identity, not the structural one); server
  `tests/night.rs`: `the_clients_sky_is_the_servers_at_every_tick` (Ticks dropped, clock on actors frames
  alone) and `night_falls_on_the_servers_clock` (test-nightfall set), 2 passed in 5.1 s.
- C sources syntax-checked with gcc -std=c23 -Wall -Wextra -Wpedantic -Werror against the generated header
  (window_main.c needs Lua headers; left to CI).
- CI run 48446926801 on task/day (ea24f56d): linux and windows green. Main since the branch point
  (fdb5ebf3) changes only the project's STATE.md. Earlier runs failed on rustfmt, clippy doc_markdown and
  infinite_iter, c_api's welcome arity and its content folders lacking time.json; all fixed.
- Shown by, the shots: CI run 48450095747 on task/day (30f30166), linux and windows green, its Scenarios
  step with `scripts/sky.sh day` and `scripts/sky.sh night` (bundle-run.sh's evidence runs sky-day and
  sky-night) shooting the standing viewpoints, near, far, horizon and cave, in a world started at noon and
  in one started at midnight: day http://rob1.lan:8765/_/s/baukdgagec, night
  http://rob1.lan:8765/_/s/dvg5sxyb4p, the run's every shot http://rob1.lan:8765/_/s/cwu7ik66th. Noon: a
  full blue sky, the land in white light. Midnight: the sky [10,13,18], the open land dim and blue-lit,
  actors drawn at the night's light; the cave viewpoint looks down a ravine open to the sky, lit as the
  sky lets it, darker to its unlit floor. The other drawn scenarios (doll-close, doll-grounded, crowd,
  pitch) pass with the base content now starting at dusk.
- Perf, the standing frame run (`mise run deploy U-5RFBKF3TATFB4GUA frame`) on the reference machine,
  rob1 while britkab2 is under maintenance (D-XOGMLIGS5HT6DYH4), powersave, both valid (other processes
  1.2 % and 1.4 % of the CPU during the runs, at most 7 %); before main's e7382431, after task/day's
  30f30166. p99 against rob1's budgets (D-CBCY4M2MH23FPM7A), before → after:
  - GPU per frame 8.8–9.0 → 9.3–9.5 ms (14 ms); terrain 6.1–6.2 → 6.9–7.0 ms (its 7 ms share; p50
    4.9 → 5.5, mean 4.8 → 5.1); actors 0.59–0.60 → 0.54 ms (4 ms); upload 2.5 → 2.2 ms.
  - Main-thread CPU per frame 3.9 → 4.0 ms (8 ms); pump 1.3 → 1.4 ms, draw 0.37 → 0.40 ms (3 ms a system).
  - Terrain's rise, about 0.7 ms at p95 and p99, is the sky's per-fragment work (`brightness` of the sky
    light through the curve and the light colour's gamma) and puts terrain at its 7 ms share; accepted by
    no one here: the budget is the owner's.
  - Launch to first frame 322 → 1944 ms (3 s), connect to playable 3.2 → 4.4 s (5 s): the after run
    waited 10 s for a quiet host first, with 5.5 % of the CPU used by others then; neither touches the sky.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: a test-only `Tick` drop (core `Shared::ignore_ticks` under `test-peers`, capi
  `CoreApi::ignore_ticks` under `test-inputs`, which now enables `mork-core/test-peers`): how a scenario loses
  Ticks alone; design-level, for the lead to record or reject
- [ ] backlog: base content now starts at 19:00 (dusk, sky level about 10.6): every existing CI shot is at dusk
- [ ] learning: a scenario's actors frames need no world: the server sends one per tick to a seated player
- [ ] backlog: terrain's GPU p99 at 6.9–7.0 ms of its 7 ms share after the sky (from 6.1–6.2 ms): the sky's
  per-fragment work is the candidate to move per vertex or per frame before night's lights add theirs
- perf: frame run on rob1 before → after, p99: GPU 9.0 → 9.5 ms, terrain 6.2 → 7.0 ms (share 7), main-thread
  CPU 3.9 → 4.0 ms

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 day built: core day, time.json, Welcome's game time, capi clock and sky, client sky uniforms, scenarios
- 2026-12-10 CI green (48446926801); day and night shots in CI (48450095747); perf measured on rob1, before and after
