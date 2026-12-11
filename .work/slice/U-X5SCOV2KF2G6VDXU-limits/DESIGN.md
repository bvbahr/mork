# Design

## Problem

The owner (2026-12-09): "design some fixtures to test the limits. I can also run them on my machine, and we'd
measure all the KPIs like frame time, fps, p95/99 and load and so on."

What mork has today answers "does this one load fit?", never "how much fits?". The frame scenario
(`frame.sh`), its unsynced twin, the crowd (`crowd.sh`), dig (`dig.sh`), the measured scenarios
(`scenarios.sh`) and the world tests (`world.sh`) each run one fixed load and report it under a stamp. The budgets they are read
against (D-CBCY4M2MH23FPM7A) are fixed points; nothing finds the actor count, the view distance or the player
count at which a budget breaks on a given machine. That is the number a platform needs (D-3POLEMZNRYHNLS6C): a
second game asks "how many skinned actors, how far, how many players", in the engine's units, not deadvox's.

Four gaps stood between the existing runs and a limit when the slice opened. The trial instruments (unit 1,
Ordering) closed the first three, the trial driver (unit 2) the fourth.

1. **No steady window.** Every client timing counted from the first frame, so a run's p99 held the join, the
   GPU's wake and the view distance still filling (L-CXZSX7O7KT4JLZLZ). A limit must be read on a held load.
   Closed: a `window` run reads its figures over the measured window; a run of ticks still reads the whole visit.
2. **No p95, no fps, no process figures.** `MorkSummary` carried p50 and p99 only; fps was nowhere; memory was
   read only at each block's freeze; the client's whole-process CPU and its GPU memory were not read at all.
   Closed: `MorkSummary` carries p95, the `window:` line fps and process CPU, and the `memory at exit:` line,
   which every visit prints (client/src/measure.h says why), resident and GPU memory.
3. **No void verdict outside the suite.** `frames_run` and `world.sh` never exited 3: a run taken on a loaded
   host passed as evidence (B-AHDLGENGYCIIONZC). budget.sh was not in the bundle, and the 7 % limit
   (`TEST_OTHERS_PERCENT`) lived in mise.toml, which no bundle carried. Closed for every frame run that measures
   (budget_run_measures) and for world.sh; the bundle carries budget.sh and the limits in `measure.env`.
4. **No ramp, no verdict against budgets, no report, and no way to run it by hand elsewhere.** Closed: `harness
   trial run` walks a trial's rungs, judges them against trials.json and writes the one report; `mise run bundle`
   and trial.sh's results archive carry a trial to another machine and back.

## Terms

The owner's "fixture" is a **trial** here: one dimension, stepped until a budget breaks. A trial's points on its
dimension are its **rungs**, declared in order; one run at one rung is a **rung run**. "Fixture" is taken
(scripts/fixtures.sh makes the actor fixtures) and "step" is budget.sh's (`step`, `drawn_step`); "climb" is the
player's ledge movement and "ladder" a game word in the horde milestone. Code and reports say "the reference
machine", never its host name, which AGENTS.md's Drive alone holds.

## Approach

### Shape: a trial walks rungs; each rung run is a run that exists today

Each rung run is one run of an existing script (or a small extension of one), stamped as today, which writes
its logs and stamp into a rung folder and exits 0 (ran), 1 (failed), 2 (refused) or 3 (void). The void verdict
is the rung run's own (Validity); the **driver** reads exit codes for it and never judges void itself (of a
void view rung run it asks the run's own gate whether the view's not being whole alone voided it: `capped-join`,
or, the third time in a row, `capped-whole`, below). The
driver chooses the rungs, runs each, judges each ran rung against the budgets, and writes the report. This keeps
one way per thing: the actors trial's rung run *is* the crowd run, so `crowd.sh`'s stress role is folded into
the trial rather than duplicated (Reuse).

### The trials

The slice ships three, in order of value. Edits and the UI script are out of scope (Harvest; owner call C5).

| # | Trial (engine term) | Rung run | The rung's value comes from | Rungs | Cap |
|---|---|---|---|---|---|
| 1 | `actors`: skinned actors drawn | `crowd.sh` (frames_run, unsynced) on content set `trial-actors` | `--actors N` (exists) | 64, 96, 128, 192, 256, 384, 512, 768, 1024, 1536, 2048, 3072, 4096 | the last rung, or memory (verdicts) |
| 2 | `view`: view distance held, meshed and drawn | `frame-unsynced.sh` on set `trial-view-<m>` | one precompiled content set per rung | 32, 48, 64, 96, 128, 160, 192, 224, 256 m horizontal (tools/harness/trials.json); vertical 48 m throughout (D-CBCY's), coarse rings scaled with it | the last rung, a view not whole in the measured window's longest wait, a view not kept whole over its window three runs in a row, or memory |
| 3 | `players`: players seated and replicated | the world-test scenario `players_limit`, `#[ignore]`d, run by name through `world.sh`, one fresh process a rung | `MORK_TRIAL_PLAYERS` read by the scenario | 1, 2, 3, 4, 6, 8, 12, 16, 24, 32, 48, 64 | the last rung (`MAX_PLAYERS`, 64; the scenario raises the set's seats to the rung) |

Why this order:
- **actors** first: the horde milestone's open gap (5.6 ms against 4, now about 23 ms with the doll in the mix:
  B-H4A3HQP4RZLBSDJG); `trial-actors` restores the framed, single-kind crowd, and the horde milestone still needs a
  measured run and a judgement of the combined actor and upload GPU time (B-RETNLXFQNLMZ63M3).
- **view** second: it sets what "a stronger machine sees farther" means (D-CBCY's memory clause) and exercises
  memory, join time, meshing and terrain GPU together; every input exists.
- **players** third: the shared-world milestone's tick and bandwidth; headless; the scenario machinery exists
  (`support::world`'s `Crowd` phases, `join_and_open`, `residency_settled`, `support::busiest` for a connection's
  bytes as a `Kbit`, `tick_busy`).

Per trial, what is held steady and what the limit is:

- **actors.** The crowd stands on a jittered grid, walking in circles (crowd.c), all of the one kind content
  names, framed by one held viewpoint: the `trial-actors` set carries the framing, the kind and the default
  count (B-RETNLXFQNLMZ63M3's framing and kind; the count stays a run argument, Harvest). Judged: GPU p99
  (14 ms), main-thread CPU p99 (8 ms), the longest any system took in a frame (`system.max`, 3 ms), and the
  actors' own GPU share (gpu-actors +
  gpu-upload, 4 ms). It reports two limits, the actors' share and the whole frame, each with the triangles
  and bones drawn at it, so the number converts to another game's meshes.
- **view.** One viewpoint at the content's centre, looking along the horizon. The window opens only once the
  view distance is whole: `view_distance_resident == view_distance_chunks` and `view_distance_meshed` equal to
  it (L-CXZSX7O7KT4JLZLZ), both counts reported at the window's open and close beside the live pages and the
  runs drawn (the terrain renderer's own count, the load it drew). Judged: the frame's budgets as above,
  resident memory (2 GiB), GPU memory (1 GiB) where read, and join to playable (5 s). Reports the limit and
  which budget bounded it (often join time first, on a slow CPU).
- **players.** One release world-test process a rung, so a rung inherits nothing from the last and Narrow and
  Confirm can run rungs in any order. The scenario seats the rung's players, waits for `residency_settled`,
  then holds the window: all but the last walk one shared 24 m circle, jumping, so each sees all the others;
  the last joins with the client's view distance open and stands at the centre, so rung 1 is the viewer alone.
  The walkers are the worst case for replication, which is what grows with the count (spread walkers measure
  streaming, which the 8-walker scenario already holds). Read as the difference of two `ServerStats`
  snapshots around the window (`Distribution::since`, new). Judged in the scenario, with the constants the
  world scenarios already use: tick `busy_cpu` p99 (`tick_p99_limit`) and the steady send rate to the busiest
  player (`STEADY_KBIT_LIMIT`). `missed_ticks` and `load_overruns` are wall-time bounds that a loaded host
  breaks (D-XZPKTZAKR3B25SHE): a rung that breaks on them alone is **host-bound**, reported, never a limit.
  The scenario prints one verdict line (`trial: holds`, `breaks <kpi> ...`, `host-bound <counter> ...`) after
  its figures, and the join time of the rung's last player (`join_and_open`'s figure). The scripted clients
  share the machine with the server: the tick is judged on the sim thread's CPU, which their load does not
  enter; the report gives the process's CPU and the sim thread's ticks; the rest is the scripted clients' and the
  server's other threads together.

### Walking the rungs, one rule for every trial

1. **Ascend.** Run every other rung from the first, then the last rung if the stride skips it, once each,
   until every limit the trial reports has a rung that breaks it or the rungs run out. **Narrow** and
   **Confirm** run per limit, reusing rung runs already made.
2. **Narrow.** Bisect over the declared rungs between the last that held and the first that broke, until they
   are adjacent. The rungs are spaced at about a fifth or less, coarser than the run-to-run spread here and
   finer than any decision needs.
3. **Confirm.** Re-run those two adjacent rungs, alternated, until each has three runs. The limit is **settled**
   when the lower rung holds in all three and the upper breaks in at least two; otherwise **unsettled**, and the
   report says which way each run went.
4. **Stop.** A void rung run (exit 3) is re-run, at most twice; a third void ends the trial as void, unless all
   three were the view not kept whole over its window, each on a host its own gate found quiet, which caps the
   trial there (`capped-whole`). A failed rung run (exit 1) ends it as failed, with its log.

A ran rung's verdict is **holds** (every judged figure within its budget), **breaks** (names each figure over,
its value and its budget) or **host-bound** (players only, above). Each limit's outcome, in the `state` of its
entry in `limit.limits`:

| State | When |
|---|---|
| `settled` / `unsettled` | Confirm, above |
| `breaks-at-floor` | the first rung breaks a budget (a first rung capped by memory or the view, or host-bound, takes that state instead): the machine misses the budget with the least load the trial has, which the reference machine's UHD 620 may do on D-CBCY's GPU budget; the report gives the first rung's figures and the budget missed |
| `holds-at-cap` | the last rung holds |
| `capped-memory` | a rung run's process tree passed 80 % of the machine's `MemAvailable` as read when the rung run started; the driver polls the tree's resident memory live and ends the rung run there, before swap measures the disk; the limit is then "below this rung, bound by memory" |
| `capped-join` | a view rung run whose measured window never opened (the view was not whole in the window's longest wait) where its own gate finds no other reason (verdict.rs `view_capped`); the limit is then "below this rung, bound by the join" |
| `capped-whole` | the third view rung run in a row whose measured window opened with the view whole and closed with it not whole, not short of its frames, where its own gate finds no other reason (verdict.rs `view_capped`); the limit is then "below this rung, bound by keeping the view whole"; the first two show as `void-unwhole`. The join's cap is taken on one run, as its window waited the longest wait and a join past it breaks the join budget anyway; this one rests on one sample at the window's close, so it is confirmed by three in a row |
| `host-bound` | the players trial's boundary rung broke only on wall-time counters |
| `void` / `failed` | Stop, above |

A percentile is judged on its bucket's upper bound, as `Distribution::percentile` does, so a limit is never
flattered (B-QOFKQFYNQF2MXYAF). No new budget is set here. On the reference machine the GPU and memory figures
are judged against D-CBCY's numbers, which the owner confirmed on rob1's Radeon (2026-12-10): a limit is "where
these numbers break on this machine".

### One home per number

- **Client budgets, rungs and caps** (GPU 14 ms, main thread 8 ms, system 3 ms, actors' share 4 ms, resident
  2 GiB, GPU memory 1 GiB, join 5 s; each trial's rungs; the 80 % memory cap) live in one data file,
  `tools/harness/trials.json`, each budget row citing D-CBCY4M2MH23FPM7A; the driver reads it, bundle.sh ships
  it. The view trial's rungs are listed there and nowhere else: the driver's unit test holds that every listed
  view rung has a `trial-view-<m>` content set and every such set is listed.
- **Server budgets** stay where the world scenarios already hold them, once each: `tick_p99_limit`
  (server/tests/support/mod.rs) and `STEADY_KBIT_LIMIT` (server/tests/world.rs). The players scenario uses
  those constants and judges itself, so trials.json holds no server number and no value has two copies.
- **The void limits** (`TEST_OTHERS_PERCENT`, `TEST_QUIET_WAIT_SECONDS`) stay in mise.toml as their one home;
  bundle.sh writes the values it was built with into the bundle's `measure.env`, which bundle-run.sh exports,
  so a rung run reads them as a checkout's run does.

### The steady window

A content viewpoint may be the measured one: `view.json`'s viewpoint gains an optional
`measure: { warmup_ms, window_ms, least_frames, longest_ms }`. The camera already holds the first viewpoint
until every chunk is in (window_main.c `place_camera`); at a measured viewpoint, once the view distance is whole
and the warm-up has passed, the client clears the core's timings (`mork_core_timings_clear`, new) and, with
them, its own frame count and the GPU's untimed-frame counter, so every figure covers the same frames; it prints
`mark measure-open`. The window closes after `window_ms` or `least_frames` frames, whichever is later; its close
ends the visit, and `--ticks` is refused with a measured viewpoint, so the visit's length cannot cut a window
short. A window that reaches `longest_ms` short of `least_frames` closes there and the client reports it short,
which `frames_run` turns into a void rung run (exit 3): too few frames for a p99. At close the client prints

```
window: <frames> frames over <ms> ms, <fps> fps; process cpu <ms> ms; view <resident>/<meshed>/<chunks> chunks at open, <resident>/<meshed>/<chunks> at close, <pages> live pages, <runs> runs drawn[; not whole at close][; short of <n> frames]
```

(client/src/measure.h holds the line's contract.) The live pages are every mesh page the core holds, seen or
not; the runs drawn are those the renderer drew in the window's last frame, so two views with one page count
still report the terrain each drew.

and then its timings as today. GPU memory is the client's own `/proc/self/fdinfo` DRM usage keys
(`drm-total-*`) for its render node, read at close. Any driver without DRM fdinfo memory keys reads `unknown`,
which is "not judged", never "holds".

Defaults for the trial sets: warm-up 3 s, window 20 s, least 1200 frames (a p99 on twelve frames or more),
longest 60 s. Only the `trial-*` sets carry `measure`; the standing frame scenario keeps its whole-run figures,
and whether it adopts a window is a backlog item, as it moves every baseline.

### KPIs and the one report

Every KPI comes from a line some code already prints, or from the one `window:` line above; the stamp is the
existing stamp, one per rung run.

| KPI | Source (existing unless marked) | Clock |
|---|---|---|
| frame time p50/p95/p99/max | `timing frame-interval` | wall |
| fps | `window:` (new): frames over the window | wall |
| main-thread CPU p50/p95/p99 | `timing frame` | thread CPU |
| per system max, judged as `system.max`; each system's p99, reported | `timing pump`, `actors-pump`, `actors-script`, `draw`, `ui`, `ui-script`, `terrain-upload` | as each names |
| GPU p50/p95/p99, and its splits | `timing gpu`, `gpu-actors` + `gpu-upload`, `gpu-terrain` | gpu timer |
| untimed GPU frames | `untimed gpu frames:` (over the window) | |
| client process CPU over the window | `window:` (new) | process CPU |
| tick p50/p99, wall p99, lateness p99, missed | the server's stats print over the whole run, reported and not judged for actors and view; the scenario's window difference, judged, for players | thread CPU, wall |
| load and others' share | the rung run's stamp: `load-before`, `load-after`, `others` | |
| resident memory | `memory at exit:` as the visit ends; `memory ... frozen:` lines | |
| GPU memory | `memory at exit:`, from the client's own fdinfo | |
| bandwidth | server: steady kbit/s to the busiest player (players); client: `link` lines | |
| join time | `mark connect-to-playable`, with first-chunk and near-meshed; players: the last joiner's | wall |
| the load drawn | `actors:` (count, and triangles and bones drawn, new), view counts, live pages and runs drawn from `window:` | |

p95 is new: `MorkSummary` gains `p95_low_us` and `p95_high_us` (core/src/metrics.rs, then the C header by
cbindgen, its digest by the build, D-MCHY5XMDLE43RFHO), and report.c prints `p95` between p50 and p99.

**The report**, per trial run, in `out/run/trials/<trial>/`:
- `report.json`, the machine-readable one:
  ```
  { "schema": 2, "trial": "actors", "unit": "actors", "memory_cap_percent": 80,
    "machine": { <the first rung run's stamp, part by part>, "measured": true|false, "reference": true|false,
                 "deploy_target": <deploy's target>|null, "display": <the render path>, "composited": true|false },
    "budgets": [ { "kpi": "gpu.p99", "limit_us": 14000, "ref": "D-CBCY4M2MH23FPM7A" }, ... ],
    "rungs": [ { "value": 512, "run": 1, "exit": 0, "outcome": "ran", "failure": null,
                 "verdicts": { "frame": { "verdict": "breaks", "figures": { "gpu.p99": 17400, ... }, "unjudged": [],
                                          "broke": [ { "kpi": "gpu.p99", "said": "17400 us over its 14000 us" } ] } },
                 "timings": { "frame-interval": { "p50": [lo, hi], "p95": [...], "p99": [...], "max": n, "mean": n, "counted": n }, ... },
                 "window": { "frames": n, "fps": n }, "memory": { "resident_bytes": n|null, "gpu_memory_bytes": n|null },
                 "window_line": "window: ...",
                 "join_us": n, "tick": { ... }, "own_share_us": n, "load": [ "actors: ..." ],
                 "scenario": { "tick.p99": n, "steady": n, "missed_ticks": n, "load_overruns": n }, "queue": { "refused": n, "most_out": n, "capacity": 16384 },
                 "polls": { "count": n, "elapsed_us": n, "longest_us": n, "cpu_us": n },
                 "stamp": "rungs/512-1/crowd.stamp", "folder": "rungs/512-1", "others_percent": 0.4,
                 "resident_peak_bytes": n, "memory_cap_bytes": n } ],
    "limit": { "limits": [
                 { "bound": "frame", "state": "settled", "value": 384, "next": 512, "bound_by": ["gpu.p99"], "trial_cap": false,
                   "spread": { "held": { "gpu.p99": { "range": [lo, hi], "noisy": false } }, "next": { ... } },
                   "pressure": { "capacity": 16384, "held": { "refused": 0, "most_out": n }, "next": { ... } } } ] },
    "feel": null }
  ```
- `report.md`, the human table rendered from the JSON by the driver: one row a rung run, the columns value,
  run, outcome, verdicts, fps, frame p50/p95/p99, main CPU p99, GPU p50/p95/p99, the trial's own share (the
  actors' GPU share; the terrain's for the view), tick p99, resident, GPU memory, join, others %, steady kbit/s
  (the players'), queue refused, then each limit's line with both boundary rungs' spreads and what qualifies it
  (a GPU bound on a composited display, the queue's pressure, the trial cap), each budget judged with its limit
  and its record, the machine's (host, CPU, GPU, governor, power, render path, measured,
  reference), and a line for the owner's feel.
- `rungs/<value>-<run>/`: each rung run's logs and stamp, unchanged from today's runs.

`trial compare <report.json>...` renders several reports side by side (criterion 3: the reference machine
beside the owner's), one column group a machine; a machine whose render path is composited has its GPU columns
marked not comparable (L-HIBYQSNT77ESV437).

### Packaging

**On the reference machine, through deploy.** `bundle-run.sh` gains one run per trial, `trial-actors`,
`trial-view`, `trial-players`, each in its runs and measurements lists. One run per trial, not one with an
argument, because deploy keeps one log folder per unit and run (L-F6CYOPBOJF6EGS23). `deploy.sh <unit>
trial-actors` then works unchanged: the run holds the target's lock exclusively for the whole trial, brings `out/run`
back, and `harness logs-hold` holds the trial's results as `harness trial hold` does (below). The reference machine draws on agent1's own
X11 session on :0 with the compositor off, which the host's config passes as `MORK_DEPLOY_ENV=MORK_DISPLAY=:0`.

For a rung run there to know it is measured (C3), deploy passes the target's lock path as `MORK_MEASURE_LOCK`;
bundle-run.sh waits for a quiet target, takes the lock exclusively on a descriptor the run inherits, and
`harness lock-held` finds it in fdinfo (tools/harness/src/lock.rs, L-5CWRKZQTHFB66LWP). A trial of several rung
runs under one bundle-run therefore waits once: later rungs hold the lock and skip the wait, so a burst between
rungs voids the rung rather than costing a wait.

**On the owner's machine, by hand.** The same bundle, as an archive. `mise run bundle` (new task: build,
`bundle.sh`, then `tar`) writes `$MORK_OUT/mork-bundle-<name>.tar.gz`, where `<name>` is the build's stamp name;
the owner gets it through a dert link. The owner, on their Linux desktop, with nothing else running:

```
tar -xzf mork-bundle-<name>.tar.gz && cd mork-bundle-<name>
MORK_DISPLAY=:0 scripts/bundle-run.sh trial-actors     # likewise trial-view; trial-players needs no display
```

After each trial trial.sh rewrites one archive, `out/trials-<host>-<name>.tar.gz`, holding `out/run/trials`
and the bundle's `provenance`, and prints its path and size. The owner sends that file back (C6); on rob1
`harness trial hold`, which deploy's `harness logs-hold` runs too, requires each counted rung run's stamp to be
there and verify, and checks every other stamp but those the report says were void or capped by memory, which
counted as no measurement (trial/mod.rs `evidence`); a malformed report is refused, and the provenance's checksums name the
binaries that ran, as deploy's do. The bundle needs what it needs on the reference machine: a shell, the GPU driver,
`top`, `xset` and `xrandr`.

**What is recorded about the display.** A real display cannot be checked unattended, so the run records what it
can detect and keeps judging the result, not the display (D-NBONQOCRU2UWE2FN). Detected, into the stamp's
existing `render-path` part, which already names the display: the client's `display:` line, which it prints
once its window exists (client/src/display.c, called from window_main.c beside `gpu_report`, the line made by
client/src/display_line.c), and the mode and refresh `xrandr` gives (`display_refresh_hz` exists). The line
names the X server, `xwayland` when it offers the XWAYLAND extension and `x11` otherwise (asked of X, not of
the session's environment, which over ssh describes another shell); whether a compositor runs, always under
Xwayland, whose Wayland compositor composites every window, and otherwise when a compositing manager owns the
screen's `_NET_WM_CM_S<n>` selection; the window manager's name; and the window's size. Judged as today: the
frame-interval gates, the software-renderer refusal, the untimed-frames limit. What a composited path means is
C2.

**Windows** is out of this slice (C4): the stamp reads `/proc` and sysfs, `xrandr` and `xset` do not exist
there, thread CPU is coarse (D-NBONQOCRU2UWE2FN), and the D3D11 client draws no actors (B-6AIAUXWVSCGRCF5S).

### Measurement validity

- **Warm-up.** The window opens only after the join, the view distance whole and meshed, and 3 s at the measured
  viewpoint: the GPU's wake (L-QJRSJPSAI3AV32QW) and the first frame's GPU query, which llvmpipe answers with a
  timestamp (L-BPTSVAKYFEEHHH7C), fall outside it, and the frame and untimed counters restart with it. The
  players window opens at `residency_settled`, after every player has landed.
- **Clocks.** Main-thread figures are thread CPU, so Mesa's vsync wait inside the next frame's first GPU call
  (L-BPTSVAKYFEEHHH7C) stays out of them; drawn trials run unsynced, as the crowd does, so a load past the
  refresh shows how far past, and `frames_run`'s unsynced gates prove the wait was off.
- **The view whole.** A view-distance or terrain figure counts only with its held and meshed counts beside it
  (L-CXZSX7O7KT4JLZLZ); a rung run whose window opened short of them, or closed with them short, is void; on the
  view trial either may be the view's cap (`capped-join`, `capped-whole`).
- **Repeats and spread.** The boundary rungs run three times each, alternated (Confirm); the report gives each
  judged KPI's spread over those runs, and flags a p99 spread above 10 % as noisy. Every rung run is a fresh
  process set, so it inherits no warm state but its machine's.
- **Void, in the rung run, for every frame run that measures (budget_run_measures) and for world.sh.** This advances B-AHDLGENGYCIIONZC for all of
  them, not only for trials. Before its stamp begins, a run waits for a quiet host (`budget_wait_quiet`, bounded
  by `TEST_QUIET_WAIT_SECONDS`), so a burst on the owner's desktop costs a wait, not a void; after its stamp
  ends, it exits 3 when the stamp does not verify (stamp.rs `verify`: a governor or power line that changed during
  the run is refused) or other processes' share passes `TEST_OTHERS_PERCENT` (verdict.rs `quiet`), and, on a
  measured run only (lock.rs `measured`: deploy's lock held exclusively), when the governor is not powersave
  (verdict.rs `powersave`) (C3). The harness's release binary and budget.sh ship in the bundle and the limits in
  `measure.env`. One rule, its one home in tools/harness (harness-language step 1).
- **The bucket's slack.** Percentiles are bucket bounds, an eighth wide (B-QOFKQFYNQF2MXYAF); judged on the
  upper bound, and the rungs' spacing is coarser than that.

### What is reused and what is new

Reused as it stands: `frames_run` and its gates (each drawn rung run), crowd.c (the load), the harness's stamp
(`harness stamp`, one stamp a rung run), its void rules (verdict.rs `quiet` and `powersave`, lock.rs `measured`)
and budget.sh's `budget_wait_quiet` onto its wait (wait.rs), `bundle.sh`, `bundle-run.sh` and `deploy.sh`
(packaging, locks, verify-folder), report.c's lines, the server's `ServerStats` and the world scenarios' helpers
and constants, the content overlay (`overlay.change`, as `short-view-distance.jsonnet` does).

Folded: `crowd.sh` stops being a separate stress tool. It stays the crowd's rung run on the `trial-actors` set
(framed, one kind, its default count in the set), at the count it is given; CI's shot is its 30-actor run. Its
default of 300 and its "the horde the actor budget is set for" comment are deadvox's (D-3POLEMZNRYHNLS6C) and go:
with no count given, it draws the set's.

New, smallest first:
- core: p95 in `MorkSummary`; `Distribution::since`; `mork_core_timings_clear` in the C API.
- client: the measured viewpoint, its counters' reset and the `window:` line (process CPU by `getrusage`,
  resident as report.c reads it, GPU memory from its own fdinfo); triangles and bones on the `actors:` line;
  the compositor and window manager read once into the log; `--ticks` refused with a measured viewpoint.
- scripts: `frames_run` takes a content set (`server_start` and the client's `--content` already take one) and
  ends with the void verdict, as world.sh does; world.sh passes its arguments on to world-test; bundle.sh ships
  budget.sh, trials.json and `measure.env`; deploy's exclusive hold in flock's command form with
  `MORK_MEASURE_LOCK` passed; the bundle-run entries; `mise run bundle`.
- content: `trial-actors`, and `trial-view-<m>` one per rung, each one overlay line over a shared
  `content/sets/trial.libsonnet`.
- server tests: `players_limit` in server/tests/world.rs, `#[ignore]`d, its count from `MORK_TRIAL_PLAYERS`,
  printing its figures and its verdict line.
- the driver: walking the rungs, the client verdicts from trials.json, the memory poll, report JSON and Markdown,
  `compare`, the archive. In the harness crate (Ordering).

### Ordering against open work

harness-language step 1 starts only once the in-flight branches that touch frames.sh, env.sh and bundle-run.sh
have merged (its H4). The instruments touch those files, so they are such a branch, and the driver needs step 1.
So the slice is two units in sequence, with harness-language's step 1 between them:

1. **task/trial-instruments** (now; merges before harness-language step 1 starts): p95, `Distribution::since`,
   the timings clear, the measured viewpoint and `window:` line, the display reading, `frames_run`'s content set
   and void verdict, world.sh's void verdict and arguments, budget.sh and `measure.env` in the bundle, deploy's
   lock form, the `trial-*` sets, crowd.sh's default into content, and the `players_limit` scenario. Its first
   figures: players on the reference machine through `deploy.sh <unit> world --ignored players_limit` with
   `MORK_TRIAL_PLAYERS` in the run's environment, rung by rung by hand, and the crowd and view rungs likewise, so
   the owner sees numbers before the driver exists.
2. **task/trial-driver** (after harness-language step 1): the crate's `trial` subcommand, trials.json, the
   bundle-run entries, `mise run bundle` and the archive; then the first reports from the reference machine
   and the owner's machine, and `compare`.

Other open work:
- The trials use deploy's locks and power stamp. The GPU and memory budgets are confirmed on rob1's Radeon
  (owner, 2026-12-10, D-CBCY4M2MH23FPM7A).
- **task/suite-lead-time** O1 builds world-test only for the bundle, which is where `players_limit` runs.
- **B-ZMJ5UBTQ43G7MLIE**: a software check of each trial in CI is out of scope (Harvest).
- Met or advanced here: B-RETNLXFQNLMZ63M3 (the crowd framed and of one kind), B-H4A3HQP4RZLBSDJG (its
  instrument), B-AHDLGENGYCIIONZC (every frame run that measures and world.sh). Related, not taken: B-2FX4KSGVN4YCPKWC is a
  sweep of a content knob, not a limit; it could reuse the driver later.

## Alternatives considered

- **Raising the dimension inside one process** (more actors or a farther view mid-visit, timings reset at each
  rung). Fewer joins, but every rung inherits the last one's memory and caches, and pools sized at freeze
  (D-PSG42SGCEEZ762OS) would be sized for the largest rung from the start, which changes what the small rungs
  measure. It also forces an ascending order, which Narrow and Confirm cannot keep. A fresh process a rung run,
  players included.
- **The dimension as a client flag everywhere** (`--view-distance`). A second way to set what content sets
  (D-H5IHV2IDAGC7ZF3S, D-4YGMDV6C6WHJW46H). Content sets for content; the run argument that exists (`--actors`)
  stays, since it drives the client's own measuring load, not the game's.
- **Players as N headless C clients, each its own process.** Measures the real binaries, but on a 4-core laptop
  the clients starve the server's wall clock and the run measures them. The in-process scripted clients are
  what the 8-walker scenario already trusts, judged on the sim thread's CPU.
- **A shell driver now, ported later.** Numbers sooner, but it is the harness code harness-language moves,
  written to be deleted (C1). The by-hand rung runs of the first unit give the early numbers without it.
- **A void judged by the driver.** It would be a second home for the void rule beside budget.sh's, and runs
  outside a trial would stay unjudged. The rung run judges, the driver reads its exit.
- **Budgets copied into trials.json for the server too.** Two copies of the tick's 8 ms; the players scenario
  judging with the constants the world scenarios already use keeps one.
- **A stamp part `display`.** The render path is already the part that names how frames reach the screen;
  compositing is part of that, so it is extended rather than doubled.

## Risks & open questions

- **The view trial's top rungs.** MAX_SLOTS is 65,536 (`core/src/content/client.rs`), so content admits the view
  up to 256 m by 48 m (58,357 chunks with the ring) and refuses 280 m; the session block is sized from the
  content, so the cap costs nothing until a rung asks, and the workers' queues are sized apart from it
  (`workers::MAX_QUEUED_TASKS`). The 256 m session is about 410 MB (649 with a palette past 256 kinds), which the
  reference machine's 7.6 GB may meet as `capped-memory`.
- **The reference machine's 7.6 GB.** The view trial's top rungs and 64 in-process players may meet the memory
  cap before a budget; that is `capped-memory`, reported as such, not as a limit.
- **`breaks-at-floor` on the UHD 620** is likely for the GPU budget, which left the actors and view
  trials naming no GPU limit there while britkab2 was the reference; their CPU and memory figures still stand.
  The view trial did not meet it there (GPU p99 3.6 ms of 14 at 192 m, its limit the join's); the actors trial
  has not run there yet.
- **Thermal.** Trial runs last minutes, past the turbo window of a 15 W CPU (the reference-machine unit saw runs
  of 13 to 160 s); the stamp records nothing thermal. Confirm's alternation spreads it over both rungs; a
  sustained-throttle figure is a later stamp part if the spread shows it.
- **The players scenario judges itself**, so its verdict is Rust and the client trials' verdict is the driver's.
  Both read their numbers from one place each (One home per number); the split follows where each run's figures
  already live.

## Owner calls

Each with options and a recommendation; the lead Fable-checks them before they go on a dert sheet.

- **C1, when the driver is written.** (a) The instruments and the players scenario merge now, as their own unit;
  the driver in the harness crate after harness-language step 1. (b) A shell driver now, ported in step 2.
  **Recommended: (a).** The first unit's rung runs, deployed by hand, give numbers before the driver.
- **C2, a composited display.** (a) On the owner's machine, run, record, and label the GPU figures and any
  GPU-bound limit as a lower bound; `compare` marks those GPU columns as not comparable. (b) Refuse a composited
  path everywhere. **Recommended: (a).** On the reference machine a composited path is void; if the compositor
  holds frames to the refresh the rung run fails, and the owner is pointed to an X11 session with the
  compositor off.
- **C3, the governor and power rules.** (a) Governor and power are judged on a measured run (deploy's lock held
  exclusively, the harness's lock.rs `measured`), recorded otherwise; the stamp, the 7 % others' share and the
  wait for quiet apply everywhere. (b) All rules on every run. **Recommended: (a)**: the limit on the owner's
  machine is that machine as its owner runs it, and the powersave rule exists to compare with budgets judged on
  the reference.
- **C4, Windows.** (a) Linux only in this slice; Windows as a backlog item after B-6AIAUXWVSCGRCF5S and a Windows
  stamp. (b) Now, without a stamp. **Recommended: (a)**: a result without a stamp is not a measurement
  (D-RD4M4XKIL3AKTVZI), and Windows draws no actors.
- **C5, the UI script trial.** (a) Defer it to B-XEFJO63PLFZXO4AF; the slice ships three trials. (b) A trial now,
  stopping when the script falls behind the frame (its p99 above one refresh) or the main thread's UI passes
  3 ms. **Recommended: (a)**, with (b)'s rule proposed in B-XEFJ for when a screen works every frame.
- **C6, how the owner's report comes back.** (a) Hand-run from a dert-linked bundle archive; after each trial the
  driver rewrites the results archive and prints its path and size, and the owner sends it by scp to a folder on rob1
  that the host's config names. (b) The owner gives agent1 ssh to their machine and it becomes a deploy target.
  **Recommended: (a)**, as the owner asked to run them; (b) later if repeated runs make it worth it.
