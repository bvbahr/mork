---
phase: finalize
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
awaiting the owner: terrain's GPU residual, sheet drive-calls/2026-12-10-terrain-residual.ask.json (pi verify: Must 2 needs the owner's acceptance)
The owner ruled "measure first" with a threshold fixed beforehand; the interleaved runs meet it (Evidence:
accept), so the lead can clear the gate. The lead: review and merge task/day; the owner judges how night
looks (the shots below).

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
- pi's review ("fix first") answered:
  - Unlit stays black through fog (7fda0c2a): SKY_GLSL's `fade` keeps level 0 black instead of mixing it
    toward the sky. Shown by the enclosed sets (`day-enclosed`, `night-enclosed`: view.json's fog from 4 m,
    one viewpoint down an unlit tunnel of the test terrain whose walls reach about 15.75 m, past the fog's
    start), run in CI's Scenarios as `scripts/sky.sh day-enclosed|night-enclosed`. CI run 48455942005
    (7fda0c2a), linux and windows green; both shots pure black: day-enclosed
    http://rob1.lan:8765/_/s/ztvvtka5on, night-enclosed http://rob1.lan:8765/_/s/ybxdep7bmv, every shot
    http://rob1.lan:8765/_/s/uhx3aqhcmh. Control, local software render
    http://rob1.lan:8765/_/s/ow247nv7xu: the fixed shader black, the old fog tinting the far walls sky-blue.
  - Hour validation refuses slightly negative hours (7fda0c2a): `-0.00000001` refused, `-0.0` is 0.
  - Terrain's GPU cost: frame-invariant colour work moved out of the fragment stage (block colours
    linearised once in `light_of`, the curve's log2 once in `light_curve`, 7fda0c2a); the curve evaluated
    once where one light decides (097ba907); the light kept one brightness, the sky light's hue (sRGB, as
    given) laid on the encoded colour, which a power allows (0fb89a88). The nonlinear brightness stays per
    fragment; the hue's move is exact algebra (pow(x·h^2.2) = pow(x)·h). CI run 48460580067 (0fb89a88),
    linux and windows green; its shots against 30f30166's: horizon, cave and both enclosed equal within
    one level, near and far differ in a few hundred pixels inside one actor's box, as two CI runs of
    unchanged lit code differ too (run to run). Its every shot http://rob1.lan:8765/_/s/k5wjenfjhd,
    day-enclosed http://rob1.lan:8765/_/s/cw7vptkdcg, night-enclosed http://rob1.lan:8765/_/s/pxal7k2uax.
  - Start-up: unexplained. Launch to first frame swings on main itself (322, 1443, 1649 ms) as on the
    branch (229 to 1944 ms). launch-to-init marks init's entry, before `sg_setup`, terrain's and actors'
    shaders, so it says nothing of where the swing lies; it could include shader creation. A
    `launch-to-init-end` mark (init's end; frames.sh requires it) now splits the client's start from its
    first frame; measuring the GPU's wake apart is B-PYQWHCN7EXOY4HQR's. Its first run, M1 on 3c498b94
    (valid, 2.2 % other CPU): launch-to-init 180 ms, content 18 + 11 ms, launch-to-init-end 3805 ms,
    first frame 3814 ms (past its 3 s), playable 4.96 s; terrain p99 6.3 ms, GPU 8.7–8.8 ms. The swing
    lay within init, between its entry and its end (graphics setup, world and actors' shaders), not in the
    first frame; one run, which of those init steps is not split.
- Perf, the standing frame run (`mise run deploy U-5RFBKF3TATFB4GUA frame`) on the reference machine,
  rob1 while britkab2 is under maintenance (D-XOGMLIGS5HT6DYH4), powersave, run one after another. Every
  run listed was valid (other processes 1.2–4.2 % of the CPU, at most 7 %); one more, Y1, was void (13.4 %)
  and not repeated beyond Y2. Logs in the deploy's folder on rob1 under U-5RFBKF3TATFB4GUA-<commit>.
  p99 unless said, against rob1's budgets (D-CBCY4M2MH23FPM7A):

  | run | commit | first frame | playable | GPU | terrain p99 (p50) | actors | main-thread CPU |
  |---|---|---|---|---|---|---|---|
  | B1 | main e7382431 | 322 ms | 3.2 s | 8.8–9.0 | 6.1–6.2 (4.9) | 0.59 | 3.9 |
  | B2 | main e7382431 | 1443 ms | 6.5 s | 9.0 | 6.3–6.4 (4.7) | 0.54 | 3.4 |
  | B3 | main e7382431 | 1649 ms | 3.2 s | 9.1–9.2 | 6.5–6.6 (5.0) | 0.57 | 3.8 |
  | A0 | 30f30166, before the review | 1944 ms | 4.4 s | 9.3–9.5 | 6.9–7.0 (5.5) | 0.54 | 4.0 |
  | A1 | 7fda0c2a | 288 ms | 3.2 s | 9.2–9.3 | 6.8 (5.4) | 0.55 | 3.6 |
  | X1 | 7fda0c2a, white light only (experiment) | 229 ms | 3.1 s | 8.8–9.0 | 6.3–6.4 (4.9) | 0.55 | 3.7 |
  | Y2 | 097ba907 | 278 ms | 3.1 s | 9.6–9.7 | 6.9 (5.4) | 0.55 | 3.8 |
  | Z1 | 0fb89a88 | 270 ms | 3.2 s | 9.1–9.2 | 6.5 (5.1) | 0.59 | 3.6 |
  | Z2 | 0fb89a88 | 1128 ms | 4.2 s | 9.9 | 6.9 (4.95; p95 6.2) | 0.59 | 4.1 |

  - Budgets: GPU 14 ms, terrain's share 7, actors 4, main-thread CPU 8, first frame 3 s, playable 5 s.
    Every run is inside them except B2's playable (6.5 s, on main).
  - Terrain, residual: X1 (the sky's hue dropped) is main's cost, so 7fda0c2a's 0.5 ms was the vector
    light carried through the stage. 0fb89a88 sits at main's p50 (4.95–5.1 against 4.7–5.0) and
    p95 (6.2–6.4 against 6.3 in B3); at p99, 6.5–6.9 against main's 6.1–6.6, a residual of at most about
    0.3 ms and inside the run-to-run spread. For the owner, accepted by no one here.
  - Start-up spread, launch to first frame: main 322–1649 ms over three runs, the branch 229–1944 ms
    over six; the same swing on both, its cause unexplained (above).

- Terrain's residual, the owner's ruling "measure first" (sheet drive-calls/2026-12-10-terrain-residual),
  fixed before the first run:
  - Code: main at 2c5eaf71 against task/day merged with it, so the two differ only by the task.
  - Runs: ten valid frame runs (`mise run deploy U-5RFBKF3TATFB4GUA frame`, one at a time, rob1) in
    the order main, branch, branch, main, main, branch, branch, main, main, branch; pairs are runs
    1–2, 3–4, 5–6, 7–8, 9–10. A void run is rerun in its slot and reported as void.
  - Accept if both hold: every branch run's terrain p99 is at most 7.0 ms, and the mean of the five
    paired differences in terrain p99 (branch minus its pair's main run) is at most 0.3 ms. Otherwise
    terrain is made cheaper before merge.
  - Reported: the five pairs, the mean and range of the differences in terrain p99, p50 and p95, and
    the verdict.
  - Done: main 2c5eaf71 against task/day 78113fd8 (the merge 9cec3c19 and the cache tests' fix; CI run
    48467952696 green on linux and windows). All ten runs valid (other processes 1.5–2.9 % of the CPU),
    none void. Terrain's GPU time in µs, each figure the lower edge of the timer's 64 µs bin:

    | pair | main p99 / p50 / p95 | branch p99 / p50 / p95 | Δ p99 | Δ p50 | Δ p95 |
    |---|---|---|---|---|---|
    | runs 1–2 | 6464 / 5056 / 6400 | 6464 / 4928 / 6400 | 0 | −128 | 0 |
    | runs 3–4 | 6528 / 5056 / 6400 | 6400 / 5120 / 6208 | −128 | +64 | −192 |
    | runs 5–6 | 6592 / 5120 / 6400 | 6528 / 5120 / 6464 | −64 | 0 | +64 |
    | runs 7–8 | 6592 / 5120 / 6528 | 6592 / 5056 / 6528 | 0 | −64 | 0 |
    | runs 9–10 | 6528 / 5120 / 6400 | 6592 / 5120 / 6528 | +64 | 0 | +128 |

    Differences (branch minus main): p99 mean −26 µs, range −128 to +64; p50 mean −26, range −128 to
    +64; p95 mean 0, range −192 to +128. The branch's highest terrain p99 is 6592–6655 µs.
  - Verdict: accept. Every branch run's terrain p99 is at most 7.0 ms, and the mean p99 difference
    (−0.03 ms) is at most 0.3 ms. No terrain residual is measurable at the timer's resolution.
  - Beside it, per frame p99, GPU: main 8.7–9.6 ms, branch 9.0–9.7 ms (bins' lower edges). Launch to first frame swung as
    before: main 277–2822 ms, branch 294–4175 ms. Logs: the scratchpad's U-5RFBKF3TATFB4GUA-ab-*.txt
    and the deploy folders on rob1.
- Owner's terrain rule (drive-calls/2026-12-10-terrain-residual, measure first) met and applied by the lead: gate lifted. pi verified the merge with main 2c5eaf71 and 78113fd8 (verdict merge; one nit, the cache test's stale 'five files'). Merged to main at bad293bb. Harvest: D-IBRULKICUTKAUGUH, L-T3JN3IRE76XQBCEZ, L-Q3SNOLQFDSZW5XB5, B-WFJSH6YEFUK3QFE3; terrain's headroom into night PLAN task 2's Holds.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: a test-only `Tick` drop (core `Shared::ignore_ticks` under `test-peers`, capi
  `CoreApi::ignore_ticks` under `test-inputs`, which now enables `mork-core/test-peers`): how a scenario loses
  Ticks alone; design-level, for the lead to record or reject
- [x] backlog: base content now starts at 19:00 (dusk, sky level about 10.6): every existing CI shot is at dusk
- [x] learning: a scenario's actors frames need no world: the server sends one per tick to a seated player
- [x] learning: a vector carried through terrain's fragment stage cost about 0.5 ms at p99 on rob1 where a
  scalar did not; a hue laid on the encoded colour (a power scales a product factor by factor) draws the same
- [x] backlog: terrain's p99 sits at 6.5–6.9 ms of its 7 ms share on rob1, main itself 6.1–6.6 over three
  runs: night's lights (task 2 on) start with almost no headroom
- perf: frame runs on rob1, three on main and two on 0fb89a88, p99: GPU 8.8–9.2 → 9.1–9.9 ms, terrain
  6.1–6.6 → 6.5–6.9 ms (share 7; p50 4.7–5.0 → 4.95–5.1), main-thread CPU 3.4–3.9 → 3.6–4.1 ms

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 day built: core day, time.json, Welcome's game time, capi clock and sky, client sky uniforms, scenarios
- 2026-12-10 CI green (48446926801); day and night shots in CI (48450095747); perf measured on rob1, before and after
- 2026-12-10 pi's review answered: unlit black through fog, enclosed shots (48455942005), hours, terrain's cost cut to main's spread, start-up swinging on main too
- 2026-12-10 CI green on 0fb89a88 (48460580067), its shots as before
- 2026-12-10 pi's verify: start-up's cause left unexplained; a launch-to-init-end mark added, CI green on 3c498b94 (48464253543)
- 2026-12-10 main 2c5eaf71 merged (CI 48467952696 green); ten interleaved frame runs against it: terrain's residual accepted by the owner's pre-set rule
- 2026-12-10 phase execute → finalize
