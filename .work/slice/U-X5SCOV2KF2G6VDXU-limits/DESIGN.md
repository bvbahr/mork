# Design

## Problem

The owner (2026-12-09): "design some fixtures to test the limits. I can also run them on my machine, and we'd
measure all the KPIs like frame time, fps, p95/99 and load and so on."

What mork has today answers "does this one load fit?", never "how much fits?". The frame scenario
(`frame.sh`), its unsynced twin, the crowd (`crowd.sh`), dig (`dig.sh`), the bench (`bench.sh`) and the
world scenarios (`world.sh`) each run one fixed load and report it under a stamp. The budgets they are read
against (D-CBCY4M2MH23FPM7A) are fixed points; nothing finds the actor count, the view distance or the player
count at which a budget breaks on a given machine. That is the number a platform needs (D-3POLEMZNRYHNLS6C): a
second game asks "how many skinned actors, how far, how many players", in the engine's units, not deadvox's.

Four gaps stand between the existing runs and a limit:

1. **No steady window.** Every client timing counts from the first frame, so a run's p99 holds the join, the
   GPU's wake and the view distance still filling (L-CXZSX7O7KT4JLZLZ). A limit must be read on a held load.
2. **No p95, no fps, no process figures.** `MorkSummary` carries p50 and p99 only; fps is nowhere; memory is
   read only at each block's freeze; the client's whole-process CPU and its GPU memory are not read at all.
3. **No ramp, no verdict, no report.** The step runs print lines for a person to read; nothing steps a
   dimension, judges each step against the budgets, repeats the boundary or writes one report.
4. **No way to run it by hand elsewhere.** A bundle reaches a machine only through `deploy.sh` over ssh.

## Approach

### Shape: fixtures are a ramp over today's step runs

A **fixture** ramps one dimension. Each **step** is one run of a run that exists today (or a small extension
of one), stamped as today, which writes its logs and its stamp into a step folder and exits 0 (ran), 1
(failed), 2 (refused) or 3 (void). A **driver** chooses the steps, runs each, reads its logs, judges it, and
writes the report. The step run is the unit that already carries the measurement rules (D-NBONQOCRU2UWE2FN's
gates in `frames_run`, the stamp, the void rule); the driver adds only the ramp, the verdict and the report.

This keeps one way per thing: the actors fixture's step *is* the crowd run, so `crowd.sh`'s stress mode is
folded into the fixture rather than duplicated (see Reuse).

### The fixtures, in order of value

| # | Fixture (engine term) | Step run | Dimension's value comes from | Ramp | Cap |
|---|---|---|---|---|---|
| 1 | `actors`: skinned actors drawn | `crowd.sh` (frames_run, unsynced) on content set `limits-actors` | `--actors N` (exists) | 64, 128, 256, 512, 1024, 2048, 4096 | 4096, or the first step whose client cannot make room for the crowd |
| 2 | `view`: view distance held, meshed and drawn | `frame-unsynced.sh` on set `limits-view-<m>` | one content set per step | 32, 64, 96, 128, 192, 256, 384 m horizontal; vertical 48 m throughout (D-CBCY's), coarse rings scaled with it | 384 m, or a join that does not finish inside the visit's timeout |
| 3 | `players`: players seated and replicated | a world-test scenario, `players_limit`, `#[ignore]`d, run by name | players added inside one server | 1, 2, 4, 8, 16, 32, 64 | the content's seat count, 64 |
| 4 | `edits`: builds per second shown | `dig.sh` (frames_run) on set `limits-edits`, unsynced | `--break-every` / `--place-every` (exist) | 2, 4, 8, 15, 30 builds/s | 30/s: one build a tick, the most one client may ask (the server's desk cap bounds the rest, D-6SOYHQKKW7TNWTMS) |
| 5 | `ui`: UI script work per frame | `ui-screen.sh` on set `limits-ui-<k>` | one UI content set per step | k = 1, 2, 4 ... 64 units of script work a frame | held for the owner (call C5) |

Why this order:
- **actors** first: the horde milestone's open gap (5.6 ms against 4, now about 23 ms with the doll in the mix:
  B-H4A3HQP4RZLBSDJG), its instrument lost its framing (B-RETNLXFQNLMZ63M3), and the run exists.
- **view** second: it sets what "a stronger machine sees farther" means (D-CBCY's memory clause) and exercises
  memory, join time, meshing and terrain GPU together; every input exists.
- **players** third: the shared-world milestone's tick and bandwidth; headless, so it runs on britkab2 now,
  before any display call; the scenario machinery exists (`walk_for`, `residency_settled`,
  `sent_kbit_per_s_since`, `tick_busy`).
- **edits** fourth: bounded above by one build a tick, so it mostly confirms headroom; the client half
  (remesh, light, upload, edit-shown) is what no other run ramps.
- **ui** last: no budget exists for the script thread (B-XEFJO63PLFZXO4AF), so it has nothing to break.

Per fixture, what is held steady and what the limit is:

- **actors.** The crowd stands on a jittered grid, walking in circles (crowd.c), all of one kind that content
  names, framed by one held viewpoint (the `limits-actors` set: B-RETNLXFQNLMZ63M3's framing and kind, met).
  Judged: GPU p99 (14 ms), main-thread CPU p99 (8 ms), every system p99 (3 ms), and the actors' own GPU share
  (gpu-actors + gpu-upload, 4 ms). It reports two limits: the **share limit** (the actors' 4 ms) and the
  **frame limit** (the whole frame), each with the triangles and bones drawn at it, so the number converts
  to another game's meshes.
- **view.** One viewpoint at the content's centre, looking along the horizon; the window opens only once the
  view distance is whole: `view_distance_resident == view_distance_chunks` and `view_distance_meshed` equal to
  it (L-CXZSX7O7KT4JLZLZ), both counts reported at the window's open and close beside pages drawn. Judged: the
  frame's budgets as above, resident memory (2 GiB), GPU memory (1 GiB) where read, and join to playable
  (5 s). Reports the limit and which budget bounded it (often join time first, on a slow CPU).
- **players.** One in-process server (the release world-test, as the shipped world scenarios run); each step
  seats players up to the step's count, waits for `residency_settled`, then holds the step for the window
  with every player walking one shared circle of 24 m radius, jumping, so each sees all the others: the worst
  case for replication, which is what grows with the count (spread walkers would measure streaming, which the
  8-walker scenario already holds). Read as the difference of two `ServerStats` snapshots around the window.
  Judged: tick `busy_cpu` p99 (8 ms), `missed_ticks` 0, `load_overruns` 0, steady send rate to the busiest
  player (256 kbit/s). Reports the limit, the bounding budget, and the join time of the step's last player
  (`join_and_open`'s figure). The scripted clients share the machine with the server: the tick is judged on the
  sim thread's CPU, which their load does not enter, and the report states the clients' own CPU beside it.
- **edits.** The windowed client plays its player and builds at the step's rate in its own view; window as
  for view. Judged: the frame's budgets and the tick's. Reported beside them: edit-shown p99 (wall), mesh-job
  and terrain-upload p99, builds applied and held. At the cap with every budget held it reports "holds at the
  cap", not a limit.
- **ui.** Held for C5.

### The ramp, one rule for every fixture

1. **Climb.** Run the ramp's steps in order, once each, until a step breaks or the cap is reached.
2. **Narrow.** Between the last step that held and the first that broke, bisect twice (on the geometric mean
   for the doubling ramps), so the limit is known to about a fifth of its value; a finer figure than that is
   below the run-to-run spread on these machines.
3. **Confirm.** Re-run the last step that held and the first that broke, alternated, until each has three runs.
   The limit is **settled** when the held step holds in all three and the broken step breaks in at least two;
   otherwise it is **unsettled** and the report says which way each run went.
4. **Stop.** A step that is void is re-run, at most twice; a third void ends the fixture as void. A failed step
   (exit 1) ends it as failed, with the step's log. A run that reaches the cap with every budget held reports
   "holds at the cap".

What a step's verdict is: **holds** (every judged figure within its budget), **breaks** (names each figure over,
with its value and budget), **void** (the step's stamp does not hold, or the void rules below), **failed**. A
percentile is judged on its bucket's upper bound, as `Distribution::percentile` does, so a limit is never
flattered (B-QOFKQFYNQF2MXYAF).

Budgets are read from one table in the driver, each row citing D-CBCY4M2MH23FPM7A, so a change to the decision
is a change to one table. No new budget is set here. On britkab2 the GPU and memory figures are judged against
D-CBCY's numbers as written, labelled as such, pending the reference-machine unit's gpu-memory call: a limit is
"where these numbers break on this machine", which stays true whichever GPU the budgets end up for.

### The steady window

A content viewpoint may be the measured one: `view.json`'s viewpoint gains an optional
`measure: { warmup_ms, window_ms, least_frames }`. The camera already holds the first viewpoint until every
chunk is in (window_main.c `place_camera`); at a measured viewpoint, once the view distance is whole and the
warm-up has passed, the client clears the core's timings (`mork_core_timings_clear`, new) and prints
`mark measure-open`; the window ends after `window_ms` or `least_frames` frames, whichever is later, capped at
three times `window_ms`, and the client prints

```
window: <frames> frames over <ms> ms, <fps> fps; process cpu <ms> ms; resident <bytes> bytes; view <resident>/<meshed>/<chunks> chunks, <pages> pages
```

and then its timings as today. Defaults for the limits sets: warm-up 3 s, window 20 s, least 1200 frames, so a
p99 rests on at least twelve frames. Only the `limits-*` sets carry `measure`; the standing frame scenario keeps
its whole-run figures, and whether it adopts a window is a backlog item, as it moves every baseline.

The players fixture's window is the scenario's own: two `ServerStats` snapshots and their difference
(`Distribution::since`, new), as the 8-walker scenario already does for the send rate.

### KPIs and the one report

Every KPI comes from a line some code already prints, or from the one `window:` line above; the stamp is the
existing stamp, one per step run.

| KPI | Source (existing unless marked) | Clock |
|---|---|---|
| frame time p50/p95/p99/max | `timing frame-interval` | wall |
| fps | `window:` (new): frames over the window | wall |
| main-thread CPU p50/p95/p99 | `timing frame` | thread CPU |
| per system p99 | `timing pump`, `actors-pump`, `actors-script`, `draw`, `ui`, `ui-script`, `terrain-upload` | as each names |
| GPU p50/p95/p99, and its splits | `timing gpu`, `gpu-actors` + `gpu-upload`, `gpu-terrain` | gpu timer |
| untimed GPU frames | `untimed gpu frames:` | |
| client process CPU over the window | `window:` (new) | process CPU |
| tick p50/p99, wall p99, lateness p99, missed | the server's stats print (whole run), or the scenario's window difference (players) | thread CPU, wall |
| load and others' share | the step's stamp: `load-before`, `load-after`, `others` | |
| resident memory | `window:` (new) at close; `memory ... frozen:` lines | |
| GPU memory | the client process's `/proc/<pid>/fdinfo` DRM usage keys (`drm-total-*`), read by the driver at window close (new); `unknown` on a driver that gives none | |
| bandwidth | server: steady kbit/s to the busiest player (players); client: `link` lines | |
| join time | `mark connect-to-playable`, with first-chunk and near-meshed | wall |
| the load drawn | `actors:` (count), triangles and bones drawn at the step (new on the `actors:` line), view counts and pages from `window:` | |

p95 is new: `MorkSummary` gains `p95_low_us` and `p95_high_us` (core/src/metrics.rs, then the C header by
cbindgen, its digest by the build, D-MCHY5XMDLE43RFHO), and report.c prints `p95` between p50 and p99. Nothing
else learns a new format.

**The report**, per fixture run, in `out/run/limits/<fixture>/`:
- `report.json`, the machine-readable one:
  ```
  { "schema": 1, "fixture": "actors", "unit": "actors",
    "machine": { <the first step's stamp, part by part>, "display": <the render path> },
    "budgets": [ { "kpi": "gpu.p99", "limit_us": 14000, "ref": "D-CBCY4M2MH23FPM7A" }, ... ],
    "steps": [ { "value": 512, "run": 1, "verdict": "breaks",
                 "broke": [ { "kpi": "gpu.p99", "us": [15900, 17400], "limit_us": 14000 } ],
                 "kpis": { "frame_interval": { "p50": [lo, hi], "p95": [...], "p99": [...], "max": n }, ... },
                 "stamp": "steps/512-1/crowd.stamp", "others_percent": 0.4 } ],
    "limit": { "state": "settled|unsettled|holds-at-cap|void|failed", "value": 362, "next": 512,
               "bound_by": "gpu.p99", "share_limit": 181,
               "spread": { "gpu.p99": [lo, hi] } } }
  ```
- `report.md`, the human table rendered from the JSON by the driver: one row a step run, the columns value,
  verdict, fps, frame p50/p95/p99, main CPU p99, GPU p50/p95/p99, the fixture's own share, tick p99, resident,
  GPU memory, others %, then the limit's line and the machine's (host, CPU, GPU, governor, power, render path).
- `steps/<value>-<run>/`: each step run's logs and stamp, unchanged from today's runs.

`limits compare <report.json>...` renders several reports side by side (criterion 3: britkab2 beside the
owner's machine), one column group a machine.

### Packaging

**On britkab2, through deploy.** `bundle-run.sh` gains one run per fixture, `limits-actors`, `limits-view`,
`limits-players`, `limits-edits`, each in its runs and measurements lists. One run per fixture, not one `limits`
run with an argument, because deploy keeps one log folder per unit and run (L-F6CYOPBOJF6EGS23): two fixtures
under one run name would write over each other. `deploy.sh <unit> limits-actors` then works unchanged: it holds
the target's lock exclusively for the whole fixture, brings `out/run` back, and `stamp.sh verify-folder`
checks every step's stamp. Drawn fixtures need the real display that the reference-machine unit's display call
provides; until then they run there only as a software check (below).

**On the owner's machine, by hand.** The same bundle, as an archive. `mise run bundle` (new task: build,
`bundle.sh`, then `tar`) writes `$MORK_OUT/mork-bundle-<name>.tar.gz`, where `<name>` is the build's stamp name;
the owner gets it through a dert link. The owner, on their Linux desktop, with nothing else running:

```
tar -xzf mork-bundle-<name>.tar.gz && cd mork-bundle-<name>
MORK_DISPLAY=:0 MORK_DISPLAY_NOTE="X11, compositor off, 1 monitor" scripts/bundle-run.sh limits-actors
# likewise limits-view, limits-edits; limits-players needs no display
scripts/bundle-run.sh limits-pack     # writes out/limits-<host>-<name>.tar.gz: out/run/limits and provenance
```

They send the archive back (C6); on rob1 `scripts/stamp.sh verify-folder` checks every step's stamp, and the
`provenance` file's checksums name the binaries that ran, the same as deploy's. The bundle needs what it needs
today on britkab2: a shell, the GPU driver, `top`, `xset` and `xrandr`; `limits-pack` is `tar`.

**What is recorded about the display.** A real display cannot be checked unattended, so the run records what it
can detect and what the owner says, and keeps judging the result, not the display (D-NBONQOCRU2UWE2FN):
- detected, in the stamp's existing `render-path` part, which already names the display: the session type
  (`XDG_SESSION_TYPE`, and Xwayland when `WAYLAND_DISPLAY` is set), whether a compositing manager owns
  `_NET_WM_CM_S0` (the client asks X once at start, new, a few lines in window_main.c beside `gpu_report`), the
  window manager's name, the mode and refresh `xrandr` gives (`display_refresh_hz` exists), and the window's
  size;
- said by the owner: `MORK_DISPLAY_NOTE`, one free line copied into the render path, required for a drawn
  limits run on a display the run did not start (`frames_run` refuses without it);
- judged as today: the frame-interval gates, the software-renderer refusal, the untimed-frames limit.

A composited path is labelled in the report: its GPU figures are inflated (L-HIBYQSNT77ESV437), so a GPU-bound
limit on it is a lower bound, and says so (C2).

**Windows** is out of this slice (C4): the stamp reads `/proc` and sysfs, `xrandr` and `xset` do not exist
there, thread CPU is coarse (D-NBONQOCRU2UWE2FN), and the D3D11 client draws no actors
(B-6AIAUXWVSCGRCF5S).

### Measurement validity

- **Warm-up.** The window opens only after the join, the view distance whole and meshed, and 3 s at the
  measured viewpoint: the GPU's wake (L-QJRSJPSAI3AV32QW) and the first frame's GPU query, which llvmpipe
  answers with a timestamp (L-BPTSVAKYFEEHHH7C), fall outside it. The players window opens at
  `residency_settled`, after every player has landed.
- **Clocks.** Main-thread figures are thread CPU, so Mesa's vsync wait inside the next frame's first GPU call
  (L-BPTSVAKYFEEHHH7C) stays out of them; drawn fixtures run unsynced, as the crowd does, so a load past the
  refresh shows how far past, and `frames_run`'s unsynced gates prove the wait was off.
- **The view whole.** A view-distance or terrain figure counts only with its held and meshed counts beside it
  (L-CXZSX7O7KT4JLZLZ); a step whose window opened short of them is void.
- **Repeats and spread.** The boundary steps run three times each, alternated (Confirm); the report gives each
  judged KPI's spread over those runs, and flags a p99 spread above 10 % as noisy. Each step is a fresh process
  pair (players: a fresh server per fixture run), so a step inherits no warm caches but its machine's.
- **Void rules**, the existing ones, applied per step and not re-implemented: the step's stamp must verify
  (`stamp.sh verify`: a governor or power line that changed during the run is refused); other processes' share
  must be at most `TEST_OTHERS_PERCENT` (7 %) by `budget_quiet`; before each step the driver waits for a quiet
  host as `budget_wait_quiet` does, bounded, so a burst on the owner's desktop costs a wait, not a void. On the
  reference machine `budget_powersave` applies too; on another machine the governor and power are recorded, not
  judged (C3). This is B-AHDLGENGYCIIONZC applied to these runs, through its one rule.
- **Software runs** (Xvfb, `MORK_SOFTWARE_RENDER=1`) run the fixture's first step only, as a check that it
  works, and never name a limit: the driver refuses a ramp on a software render path.
- **The bucket's slack.** Percentiles are bucket bounds, an eighth wide (B-QOFKQFYNQF2MXYAF); judged on the
  upper bound, and the ramp's fifth is coarser than that anyway.

### What is reused and what is new

Reused as it stands: `frames_run` and its gates (each drawn step), crowd.c and dig.c (the loads), `stamp.sh`
(one stamp a step), `budget.sh`'s `budget_quiet`, `budget_wait_quiet` and `budget_powersave` (the void rules),
`bundle.sh`, `bundle-run.sh` and `deploy.sh` (packaging, locks, verify-folder), report.c's lines, the server's
`ServerStats` and the world scenarios' helpers (`walk_for`, `join_and_open`, `tick_busy`, `residency_settled`,
`sent_kbit_per_s_since`), the content overlay (`overlay.change`, as `short-view-distance.jsonnet` does).

Folded: `crowd.sh` stops being a separate stress tool. It stays the crowd's step run, on the `limits-actors`
set (framed, one kind), at the count it is given; the horde instrument is its 300-actor step, CI's shot its
30-actor step. Its "stress run" comment moves to the fixture. `dig.sh` takes its two rates as arguments, its
defaults today's.

New, smallest first:
- core: p95 in `MorkSummary`; `Distribution::since`; `mork_core_timings_clear` in the C API.
- client: the measured viewpoint and the `window:` line (process CPU by `getrusage`, resident as report.c reads
  it); triangles and bones on the `actors:` line; the compositor and window manager read once into the log.
- scripts: `frames_run` takes a content set (`server_start` and the client's `--content` already take one);
  world.sh passes its arguments on to world-test;
  `MORK_DISPLAY_NOTE` into the render path; the bundle-run entries; `mise run bundle`; `limits-pack`.
- content: `limits-actors`, `limits-edits`, and `limits-view-<m>` one per step, each one overlay line over a
  shared `content/sets/limits.libsonnet`; the view fixture's steps are read from the compiled set names, so the
  ramp's values are written once.
- server tests: `players_limit` in server/tests/world.rs, `#[ignore]`d, printing one line a step in the
  `ServerStats` Display form plus its window.
- the driver: ramp, verdicts, budget table, report JSON and Markdown, `compare`, the fdinfo reader. In the
  harness crate (Ordering).

### Ordering against open work

- **task/reference-machine** (merge branch, held for the owner): this slice builds on its deploy locks and its
  `power` stamp part, so its branch merges main after that merge lands. Its **display** call gates every drawn
  fixture on britkab2, and so criterion 3's britkab2 half; its **gpu-memory** call decides only how the GPU
  limits are read, not whether they are measured.
- **task/harness-language** (owner: the harness moves to a Rust crate, after the in-flight merges). The driver
  supervises processes, parses records and judges results: by that unit's own rule it is harness code and goes
  in the crate. So: the driver is written in the crate, as `mork-harness limits`, once **step 1** has landed
  (the crate, its shipping in the bundle, and the stamp and verdict as one module the driver calls, so the void
  rule has one home). It does not wait for step 2: the step runs stay the shell runs until step 2 moves them,
  and the interface between them (a step folder holding logs and a stamp, exit 0/1/2/3) is the one step 2 keeps.
  Writing the driver in shell now would add some 300 lines of awk-judged harness that step 2 deletes.
- **task/suite-lead-time** O1 builds world-test only for the bundle, which is where `players_limit` runs.
- **B-ZMJ5UBTQ43G7MLIE** (the frame scenario in CI's Scenarios step): each drawn fixture's software check
  (first step, no ramp) joins that same step, after B-ZMJ5's frame run does, so a broken fixture shows before a
  deploy; `limits-players`' first step joins it headless.
- Met or advanced here: B-RETNLXFQNLMZ63M3 (the crowd framed and of one kind), B-H4A3HQP4RZLBSDJG and
  B-XEFJO63PLFZXO4AF (their instruments), B-AHDLGENGYCIIONZC (for these runs). Related, not taken:
  B-2FX4KSGVN4YCPKWC is a sweep of a content knob, not a limit; it could reuse the driver later.

Implementation, as the slice's tasks:
1. **instruments** (now): p95, `Distribution::since`, the timings clear, the measured viewpoint and `window:`
   line, the display reading, `frames_run`'s content set, `dig.sh`'s rates, the `limits-*` sets.
2. **players-scenario** (now): `players_limit` in world-test, printing its steps; first headless figures on
   britkab2 through `deploy.sh <unit> world --ignored players_limit` (world.sh passes its arguments on to
   world-test, a one-line change), before the driver exists.
3. **driver** (after harness-language step 1): the crate's `limits` subcommand, the bundle-run entries,
   `mise run bundle`, `limits-pack`, the software checks in CI.
4. **first reports**: britkab2 (players at once; drawn after the display call), the owner's machine, and the
   side-by-side `compare`.

## Alternatives considered

- **Ramp inside one client process** (raise the actor count or view distance mid-visit, reset timings at each
  step). Fewer joins, but every step inherits the last one's memory, caches and pools sized at freeze
  (D-PSG42SGCEEZ762OS freezes the blocks, so a growing crowd or view needs a capacity set for the largest step
  from the start, which changes what the small steps measure). A fresh process a step is what the existing runs
  already are. Kept only for players, whose dimension accumulates in a server by nature.
- **The dimension as a client flag everywhere** (`--view-distance`, `--ui-work`). A second way to set what
  content sets (D-H5IHV2IDAGC7ZF3S, D-4YGMDV6C6WHJW46H). Content sets for content; the run arguments that exist
  (`--actors`, `--break-every`) stay, since they drive the client's own measuring loads, not the game's.
- **Players as N headless C clients, each its own process.** Measures the real binaries, but on a 4-core
  laptop N cores' worth of clients starve the server's wall clock and the run measures the clients. The
  in-process scripted clients are what the 8-walker scenario already trusts, judged on the sim thread's CPU.
- **A shell driver now, ported later.** Numbers sooner, but it is exactly the harness code harness-language
  moves, written to be deleted (C1).
- **Pass/fail at the budget only** (run the standing runs at the budget's point). What exists; it cannot say
  where a limit is, which is the request.
- **A stamp part `display`.** The render path is already the part that names how frames reach the screen;
  compositing is part of that, so it is extended rather than doubled.

## Risks & open questions

- **The display gates the drawn half.** Until the reference-machine display call lands, britkab2 gives only
  players figures and software checks.
- **britkab2's 7.6 GB.** The view fixture's top steps and 64 in-process players may run the laptop into swap
  before a budget breaks; the driver stops a step whose resident memory passes half the machine's memory as
  "capped: memory", reported as such, not as a limit.
- **GPU memory on NVIDIA's own driver** gives no DRM fdinfo keys, so it reads `unknown` there; the client could
  ask `GL_NVX_gpu_memory_info`. Left as a backlog item, as the owner's GPU is not yet known for certain.
- **`crowd.sh`'s count stays an argument**, where B-RETNLXFQNLMZ63M3's notes proposed moving it into a content
  set; the framing and kind move into content as it asks. For the lead to confirm at review.
- **Edits' cap** at one build a tick per client: a limit beyond it is a players-times-edits fixture, not
  designed here.
- **Thermal.** Fixture runs last minutes, past the turbo window of a 15 W CPU (the reference-machine unit saw
  runs of 13 to 160 s); the stamp records nothing thermal. The confirm step's alternation spreads that across
  both sides of the boundary; a sustained-throttle figure is a later stamp part if the spread shows it.

## Owner calls

Each with options and a recommendation; the slice's lead Fable-checks them before they go on a dert sheet.

- **C1, when the driver is written.** (a) In the harness crate after harness-language step 1; instruments and
  the players scenario now. (b) In shell now, ported in step 2. (c) No driver yet: deploy the existing crowd and
  frame runs at a few counts by hand for rough numbers. **Recommended: (a)**; (c) on top if the owner wants a
  first look sooner, which costs no code.
- **C2, a composited display on the owner's machine.** (a) Run, record, and label the GPU figures and any
  GPU-bound limit as a lower bound. (b) Refuse a composited path. **Recommended: (a)**: it is a data point, not a
  budget's judgement, and a lower bound is still true.
- **C3, rules on a machine that is not the reference.** (a) The stamp, the 7 % others' share and the wait for
  quiet apply everywhere; governor and power are recorded, judged only on the reference machine. (b) All rules
  everywhere, powersave included. **Recommended: (a)**: the limit is that machine as its owner runs it; the
  powersave rule exists to compare with budgets judged on the reference.
- **C4, Windows.** (a) Linux only in this slice; Windows as a backlog item after B-6AIAUXWVSCGRCF5S and a
  Windows stamp. (b) Now, without a stamp. **Recommended: (a)**: a result without a stamp is not a measurement
  (D-RD4M4XKIL3AKTVZI), and Windows draws no actors.
- **C5, the UI fixture's stop.** (a) Defer the fixture to B-XEFJO63PLFZXO4AF; the slice ships four. (b) Stop when
  the script falls behind the frame (its p99 above one refresh) or the main thread's UI passes 3 ms. **Recommended:
  (a)**, with (b)'s rule proposed in B-XEFJ for when a screen works every frame.
- **C6, how the owner's report comes back.** (a) Hand-run from a dert-linked archive, the `limits-pack`
  archive sent back by scp to a folder on rob1 that the host's config names. (b) The owner gives agent1 ssh to
  their machine and it becomes a deploy target. **Recommended: (a)**, as the owner asked to run them; (b) later
  if repeated runs make it worth it.
