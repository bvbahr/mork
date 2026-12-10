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
Coder on the branch task/day: CI on the branch (linux, windows); then the day/night shots
(scripts/sky.sh in ci.yml's Scenarios step, not yet written) and the perf line on the reference machine,
before and after; neither done yet: the weekly usage ran out.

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
- [ ] backlog: the shots of day and night in CI (`scripts/sky.sh`, ci.yml Scenarios), not written
- [ ] backlog: base content now starts at 19:00 (dusk, sky level about 10.6): every existing CI shot is at dusk
- [ ] learning: a scenario's actors frames need no world: the server sends one per tick to a seated player
- perf: not measured yet (usage ran out); the frame run before (main) and after is owed

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 day built: core day, time.json, Welcome's game time, capi clock and sky, client sky uniforms, scenarios
