---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - 'Every instrument listed for task/trial-instruments in slice/limits'' DESIGN.md (ordering, item 1) is in, as the design specifies: p95, Distribution::since, the timings clear, the measured viewpoint and window: line, the display reading (compositor recorded in every stamp), frames_run''s content set and void verdict, world.sh''s void verdict and arguments, budget.sh and measure.env in the bundle, deploy''s lock form, the trial-* content sets, crowd.sh''s default into content, the players_limit scenario'
  - 'A deploy run on the reference machine counts as measured: budget_lock_held reads deploy''s exclusive hold as held'
  - First figures from the reference machine, rung by rung by hand, for players, actors and view, in Evidence with their stamps
  - CI (ci.yml linux and windows) green on the branch
---

# task/trial-instruments

## Purpose
The instruments slice/limits' trials stand on (DESIGN.md, ordering item 1): a measured window and its figures, the void verdict in every measured run, the content sets the trials step through, and first figures from the reference machine read rung by rung by hand, before task/trial-driver drives them.

## Scope
In: p95; `Distribution::since`; `mork_core_timings_clear`; the measured viewpoint (`measure` on the last viewpoint) and the client's `window:` line; the `display:` line and the compositor in the render path; frames_run's content set and void verdict; world.sh's arguments and void verdict; budget.sh and measure.env in the bundle; deploy's flock command form; the trial-* content sets; crowd.sh's default count in content; the `players_limit` scenario; first figures by hand.
Out: the trial driver and the report (task/trial-driver); Windows (C4); new budgets.

## Context & constraints
- Branch task/trial-instruments from main; merges before harness-language step 1 (it touches frames.sh, env.sh, bundle-run.sh).
- Rules reused, not re-implemented: the stamp, budget.sh, frames_run's gates (DESIGN.md, One home per number).
- The reference machine draws on agent1's X11 session on :0, compositor off; deploy runs bare and takes its own locks.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Core and client done. Now: the scripts' void verdict, the bundle and deploy, the content sets, players_limit, CI, the figures.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 Opened by the lead in 70ad155, whose Work: trailer carries new's whole output line by mistake; this commit carries the correct one.
- 2026-12-09 core: p95 in every summary, `Distribution::since`, `Histogram::clear` and `mork_core_timings_clear`; a viewpoint's `measure` window, only on the last, passed to C as `MorkViewSettings.measured`/`measure`
- 2026-12-09 client: the measured window (measure.c: warm-up once the view is whole, the timings and GPU counters cleared at open, the `window:` line at close, `--ticks` refused with a measured viewpoint), the `display:` line (X server, compositor, window manager, window), triangles and bones on the `actors:` line. Deviations from DESIGN.md: process CPU by `CLOCK_PROCESS_CPUTIME_ID` (one call, nanoseconds) rather than `getrusage`; Xwayland read from the X server's XWAYLAND extension rather than `XDG_SESSION_TYPE`, which over ssh names the ssh session
- 2026-12-09 content: trial.libsonnet (the measure defaults, 3 s warm-up, 20 s window, 1200 frames, 60 s longest; a measured viewpoint's hold within its warm-up, now validated, so its shot falls before the window), trial-actors (one framed viewpoint, the bogling, 256 by default) and trial-view-<m> for 32, 48, 64, 96 and 128 m. The rungs from 160 m up do not compile: a session holds at most MAX_SLOTS (16384) chunks, which 128 m by 48 m with its kept ring (15925) nearly fills (core/src/content/client.rs); owner call below
- 2026-12-09 scripts: frames_run takes a content set and a `window` mode, waits for a quiet host and ends with the void verdict (budget.sh's `budget_run_wait`/`budget_run_verdict`, `budget_why_void` shared with budget_judge; a compositor voids a measured run, C2); world.sh passes its arguments on and judges likewise; the render path names the display's mode and the client's `display:` line; crowd.sh is the actors trial's rung run (`crowd.sh [actors]`, the count from the set), frame-unsynced.sh takes a view rung's set; stamp-test covers the run verdicts. A software run (CI) is stamped and not judged
- 2026-12-09 packaging: bundle.sh ships budget.sh and writes measure.env from mise.toml's limits, which bundle-run.sh exports; `world` takes arguments; deploy holds the target's lock by flock's command form, so the run finds it among its ancestors (checked here: `budget_lock_held` under `flock -x <lock> sh -c ...` reads exclusive), passes it as MORK_MEASURE_LOCK (absolute) and forwards MORK_TRIAL_PLAYERS
- 2026-12-09 server tests: `players_limit` (#[ignore]d, MORK_TRIAL_PLAYERS): the server's seats raised to the rung, players seated a metre apart, the last joining with the client's view distance (`join_and_open`) and standing at the centre, the others walking a 24 m circle, jumping; the window read by `Distribution::since` between two ServerStats; prints its figures, then `trial: holds|breaks ...|host-bound ...` (players_trial::verdict, unit-tested). Locally in debug, 3 players: holds, tick p99 127 us, 95 kbit/s. Terrain stops some walkers short of their places, where they jump on; the scenario asserts every player stays within half the interest of the centre, so each sees all, and reports how many reached their places
- 2026-12-09 deploy: players rung 1 on the reference machine holds (tick p99 84 us, 79 kbit/s, 0 missed, others 0.0 %, powersave). A worktree's build folder needs unpacked assets before deploy bundles (mise run test, or mork-assets unpack, does it)
- 2026-12-09 review (Fable) fixes: window runs require only the timings taken every frame (mesh-job and ui-script only outside a window, frames_reported_on_work); an unopened window is its own stage (MEASURE_UNOPENED), so the run's end prints the whole run's figures and the void verdict is reached; the opening frame's interval, from outside the window, is left out; the `window:` line gives the view's counts at open and close and `; not whole at close`, which voids the run; MAX_MEASURE_MS bounds warm-up plus twice longest_ms (the wait for the view and the window); the window manager's check window read under a temporary X error handler and checked to name itself; players_limit opens its window at residency_settled, asserts the farthest player over the whole window, and allows the one-tick race between a snapshot's tick count and its histograms; deploy says waiting only when the lock is taken (flock -E 75) and says why rung variables are kept apart from MORK_DEPLOY_ENV; one xrandr parser. Left as is: the budget_judge comments (the function exists); frame-unsynced on an unmeasured set fails with "no window", which says why. For the driver unit: a rung under 20 fps cannot reach 1200 frames in the 60 s longest, so it reads void, not breaks; it needs a rule for that
- 2026-12-09 871b182: CI 48219260580 (roobie/mork) green, linux and windows; crowd.sh 30 under the software renderer opened its window and closed it whole, 1200 frames over 52 s. Players rungs on the reference machine, all holding, 0 missed, 0 loads waited for: 2 players tick p99 109 us, 87 kbit/s; 4 players 272 us, 102 kbit/s. The walkers reach the circle but trail their moving places past 6 m, so "at their places" counts mostly the viewer; the farthest stayed 25 m from the centre, inside half the 64 m interest. The local 4-player stall at join was rob1's load (reference: view drawn 5.1 s after the join began)
- 2026-12-09 phase execute → finalize
