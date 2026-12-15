# S7b design: the measured frame runs move into the harness

Planned by Opus against main at b69db61d and revised after design reviews 1 and 2. Each finding is answered in "Review 1, as resolved" or "Review 2, as resolved". Nothing has been written yet. This spec is the coder's only context besides the repo and S7a's design (`git show 902f5d7a:.work/task/U-C7YDXUMXCB4BWPKD-harness-frame-checks/DESIGN.md`), whose gate, runner and guards this one extends. Citations are `file:symbol`, or `file:line` at b69db61d.

## Purpose

Fifteen measured runs still go through `scripts/frames.sh#frames_run`, from five scripts:
- `frame.sh`: `frame [ticks [set]]`.
- `frame-unsynced.sh`: `frame-unsynced [ticks|set]`, a scenarios part and the view trial's rung.
- `frame-players.sh`, eleven runs:
  - `frame-players` and `frame-eyes`, scenarios parts;
  - `frame-walk`, with `frames_walk_gates`;
  - `frame-build`: rtt-100 link options, `--settle`, `frames_build_gates`;
  - `frame-beam-night` and six beam runs.
- `crowd.sh`: `crowd [actors]`, the actors trial's rung and CI's `crowd 30`.
- `dig.sh`: `dig [ticks]`, which fails without a `builds:` line.

S7b makes these runs entries in the harness's run table. They run through S7a's frames runner and stamped-run gate. S7b also:
- moves the walk and build gates into Rust, beside the report reader they read;
- turns the trial driver's rung table onto `harness run`;
- deletes the five scripts, `frames_run`, `frames_judge` and the `harness frames judge` subcommand.

The harness then owns every measured frame run's order (D-V5L3RY3OGNJDL3DT), its guard (PLAN Q4) and its gates. The shell keeps only what pitch, walkers, action and ui-screen still use, until S8.

## Is the split sound?

The slice planned S7b as one coder run and one review. That is too large. It carries:
- two run modes;
- several new runner inputs;
- a gate module;
- a reader extension;
- the trial driver;
- a migration of measure-test cases.

It splits cleanly along the run mode, because each mode has its own callers:
- **Step 1, ticks-mode runs (first).** `frame`, `dig` and the eleven `frame-players` runs, all `--ticks N`.
  - Their callers: `bundle-run.sh`, `mise-tasks/frame`, `scenarios.sh`'s `frame-players`/`frame-eyes` parts, capi's gate agreement tests, and measure-test's `started` cases for `frame.sh` and `frame-players.sh`.
  - Deletes `frame.sh`, `dig.sh` and `frame-players.sh`.
- **Step 2, window-mode runs.** `frame-unsynced` and `crowd`, which are also the trial driver's two harness rungs.
  - Their callers: `bundle-run.sh`, `scenarios.sh`'s `frame-unsynced` part, CI's `crowd 30` and `trial/rung.rs`.
  - Deletes `frame-unsynced.sh` and `crowd.sh`. Then, with no caller left, it deletes `frames_run`, `frames_judge`, `frames_window_guard_seconds` and `harness frames judge`.

Both steps are commits on this task's branch, each with its own coder run and review. The branch merges once, after step 2 and the measured deploy. The plan lets the lead split S7b only if the merge stands alone. Merging step 1 alone would put measured runs on main, unmeasured, under a changed runner. Step 1 goes first because it holds every runner input: sync, eyes, server arguments, settle, on-work, run gates and run arguments. Step 2 adds only window mode and the trial rungs.

Ties checked:
- **frames.sh after S7b.** These stay until S8:
  - `pitch.sh` and `walkers.sh` call `frames_seat`, `frames_shoot` and `frames_seats_held`, and through it `frames_seats_playing`, `frames_seats_left_why`, `frames_fail` and `frames_named`;
  - `action.sh` calls `frames_shoot`;
  - `ui-screen.sh` reads `frames_standing_ticks` and `frames_guard_base_seconds` (`scripts/ui-screen.sh:17,23`).

  The plan's "frames.sh keeps only frames_shoot and frames_seat" is too narrow. At merge the lead amends PLAN.md's S7b and S8 items to the list above.
- **`harness frames held`** stays: pitch, walkers and action call it. Only `frames judge` goes.
- **`play.sh` and `ui-screen.sh`** name `frames_judge` only in comments (`play.sh:43`, `ui-screen.sh:56`). Repoint those comments to `run/gate.rs`.
- **Seats' liveness** is already in the harness: S7a's `Player::playing` and the seat-left check in `frame_run.rs#run_body`. S7b reuses it for the measured runs' seats. The shell's copy stays for pitch and walkers.
- **zombie-mob-calls (U-ALCI4C4HAUBSCBFS) merges first.** It ports `crowd.c` into the core, keeps `crowd.sh`, and leaves "moving crowd.sh into the harness (S7b)" out of its scope. Step 2 assumes that task has merged: `crowd.c` is gone, and the core's scripted crowd stands the bench. Two things stay unchanged: the `--actors N` flag (a `u32_flag`, `client/src/launch.c:198-202`) and the line `actors: N spawned over S m` (`client/src/actors_scene.c:77`). Step 2 waits for zombie-mob-calls to merge: the coder does step 1 first, and the lead starts step 2 only after zombie lands. Step 2 then moves whatever that task left naming `crowd.sh`:
  - `bundle-run.sh`'s arm;
  - `ci.yml:156`;
  - the trial rung;
  - that task's records.

## Scope

**In (step 1)**
- The gate's pre-stamp step is renamed `preflight` (decision 1).
- Two option fields, `ServerOptions.extra_args` and `WindowOptions.sync`, each applied in a command builder split out of the spawn (decision 3).
- `FrameRun` gains `sync`, `shots`, `server_args`, `settle`, `on_work`, `beam_exposure`, `gates` and `arguments`. The run table gains measuring frame entries. The parsed visit drives the set, ticks, content and guards (decision 2).
- In `frames.rs`, the beam-exposure requirement moves from a name test to `JudgeOptions.beam_exposure` (decision 6). `frames_fail` becomes `pub(crate)`.
- A new lib module, `tools/harness/src/frame_gates.rs`, holds the walk, build and builds-asked gates. `report.rs` reads strictly the walk, settling, refetches, settled and `builds:` lines (decision 5).
- capi's two gate tests, which source the shell, become calls into `mork_harness::frame_gates`. `builds_report_line_matches_frames_judge` changes for the parsed walk types.
- Callers:
  - `bundle-run.sh` arms for the 13 runs, and `mise-tasks/frame`;
  - `scenarios.sh`'s two `frame-players.sh` parts;
  - PILLARS rows 82-84;
  - `client/src/report.h`'s list of report lines;
  - the headers of the content sets that name frame-players.sh;
  - the doc comments at `capi/src/walk_report.rs:2` and `frames.rs:6,276`;
  - `tools/harness/src/trial/plan.rs:67,70`, the comments naming `frame-players.sh players` and `eyes`;
  - `frames.sh`'s header, and the dead `frames_eyes` branch in `frames_shoot`.
- measure-test's frame `started` cases become `tests/supervise.rs` integration tests (Tests).
- Headless client guards in `run/client_test.rs` go to 2 waits for whole visits, keeping 1 for join-only spans, and `guards.rs`'s parameter is renamed `waits` (decision 2, Guards).
- Deletes `frame.sh`, `dig.sh` and `frame-players.sh`.

**In (step 2)**
- Window mode, and the arguments of `frame-unsynced` and `crowd` (decision 4).
- The trial driver's rung table runs `harness run crowd <n>` and `harness run frame-unsynced trial-view-<m>`. `tests/trial.rs` runs the players trial with a stand-in `world.sh` (decision 7).
- Callers:
  - `bundle-run.sh` arms, and `scenarios.sh`'s `frame-unsynced` part and header;
  - ci.yml's `crowd 30` line and its Scenarios comment;
  - `scripts/trial.sh`'s header;
  - `tools/harness/src/trial/plan.rs:22,24,65`, the comments naming crowd.sh and frame-unsynced.sh;
  - `content/sets/trial.ts`'s comment naming the rung scripts;
  - `core/src/content/view.rs:33-38,385,404`, which mention the "scripts' guard" and `frames_window_guard_seconds`. These become the harness's window guard (`run/frame_run.rs`).
- Deletes:
  - `frame-unsynced.sh` and `crowd.sh`;
  - in `frames.sh`: `frames_run`, `frames_judge` and `frames_window_guard_seconds`;
  - `frames.rs`'s `judge` CLI: `frames::dispatch`'s `judge` arm, its `USAGE` line and its tests at `main.rs:449-510`;
  - measure-test's frames.sh render-path grep (`measure-test.sh:151-158`).

**Out**
- pitch, walkers, action, ui-screen, play and first-person, and the frames.sh pieces they use (S8).
- The rest of B-VR2RH7FYQZKDBDNW:
  - `beam-exposure` and `actors:` lines kept raw;
  - unknown timing names;
  - the `check:` line's unjudged forms and its `: fails` tail;
  - `frames.rs#write_summary_lines`' own classification;
  - `window.rs#parse_display_line`'s shadow.

  S7b reads strictly only the kinds its gates read, plus the settle lines that frame-build brings onto the reader (decision 5).
- The world trial's rung (`world.sh … players_limit`). It stays a script rung.
- Any change to a budget, a limit, a seat's arguments or a client's arguments.

## Context and constraints

**What the shell does that the harness does not yet do** (`scripts/frames.sh#frames_run`, lines 128-205)
- **Run mode.**
  - With `<ticks>`, `--ticks N` goes before the run's client arguments, and the guard is `frames_guard_base_seconds + N`.
  - With `window`, there is no `--ticks`, and the guard is 120 + 240 s (`frames_window_guard_seconds`).
  - Anything else exits 2.
- **Sync.** `synced` unsets `vblank_mode`. `unsynced` exports `vblank_mode=0`.
- **Server arguments.** `frames_server_args` becomes `server_extra_args`, which `env.sh#server_start` appends.
- **Eyes.** `frames_eyes=1` changes three things:
  - `frames_shoot` removes `<run_dir>/<name>-viewpoints` and does not recreate it (`frames.sh:81-87`);
  - it passes `--eyes <run_dir>/<name>-eyes.png` in place of `--viewpoint-shots`;
  - the judge's `--eyes` then wants the eyes shot, taken while held (`frames.rs#check_held`).
- **On-work.** The CLI's default is `REPORTED_ON_WORK_TIMINGS` for ticks mode and none for window mode. `frame-build` gives `mesh-job worker-job`.
- **Run gates.** `frames_run_gates` runs after the judge passed: walk, build, or dig's `grep -E '^builds: '`. That grep prints the line, and under `set -e` a missing line fails dig.
- **Measuring.** All 15 runs are `measures: true` (`runs.rs:77-90,116`). `budget_run_wait` waits for a quiet host unless the run holds the measurement lock. `wait::run_wait` already does both.

**What frame-build is** (`frame-players.sh:106-121`, from frame-build-settled 7d95b930)
- Server: `--link-latency-ms 50 --link-loss-permille 20 --link-seed 1`.
- Seven seats, each the standard seat plus `--latency-ms 50 --loss-permille 20 --seed <3..9> --settle`.
- Windowed client: `--latency-ms 50 --loss-permille 20 --seed 2 --settle --place-every 21 --break-every 30`. It runs with eyes, unsynced, and on-work `mesh-job worker-job`.
- frame-build is the only run whose windowed client settles.
- Under `--settle` the client prints, as it settles:
  - `settling walk moving:` and `settling walk stationary:`;
  - `settling refetches:`;
  - the visit log's `settled: at server tick N, M ticks heard`.

  At the end it prints `refetches:`, but only when the measured window was not closed (`client/src/window_main.c:1155-1195,1430-1458`, `visit.c:344`). `frames_build_gates` reads none of these lines. `ClientReport::read` skips them silently today, because none starts with a kind it knows.

**How long a windowed client's visit can take** (`client/src/visit.c`; T is content's `visit.timeout_ms`)
- `begin` sets the deadline to start + T (`:15`).
- Without `--settle`, joining adds the ticks' time to that same deadline (`:424-430`). Join and ticks share one T.
- With `--settle`, joining resets the deadline to now + T for the wait to settle (`:427`). Settling resets it again, to now + T + ticks (`:346-348`).
- Once the ticks are heard, a visit that `stays` has no deadline. It stays for the camera path, the measured window or the eyes (`window_main.c:1321`).
- Leaving resets the deadline to now + T (`:370`). The shot, and so the client's own quit, waits for the visit to be done (`window_main.c:954`).

So a visit's waits are 2 T without `--settle` (join, then leave) and 4 T with it (join, settle, the reset after settling, then leave). Both come on top of its stay. S7a counts 1 (`frame_run.rs:146`, `client_guard(1, …)`), which is one T short: the leave. Today its 30 s margin covers that, because T is 30 s in `content/local/client.ts`, but only by coincidence.

**The harness pieces to reuse** (S7a)
- `run/gate.rs#run_stamped`, `run_steps`.
- `run/frame_run.rs`: `FrameRun`, `compute_guards`, `client_args`, `run_body`, `run_window_client`, `run_supervised`.
- `run/guards.rs`: `GUARD_MARGIN`, `SLOWEST_DRAWN_FRAME`, `visit_span`, `client_guard`, `server_guard`, `ticks_span`.
- `window.rs`: `ViewTiming { camera_path, measure_span, viewpoints, check_settle_frames }` and `viewpoint_span`. `measure_span` is `measure_window_span`: warm-up plus twice `longest_ms`, read from the last viewpoint.
- `server.rs`: `Server`, `Player::join`, `Player::playing`.
- `frames.rs`: `judge`, `judge_with`, `gates`, `check_held`, `frames_fail`.
- `report.rs`: `ClientReport::read`, `parse_builds_predicted`.

**Where the budgets are judged**
A frame run does not judge budgets. It writes these files in `$MORK_RUN_DIR`:
- `<name>-client.log`, `<name>-server.log` and `<name>-seat-<i>.log`;
- `<name>.stamp`;
- `<name>.png`, and either `<name>-viewpoints/` or `<name>-eyes.png`.

`harness scenarios judge` reads them against `trials.json`'s `scenarios` parts (`scripts/scenarios.sh:47`). The trial driver reads a rung's logs (`trial/logs.rs`). Each measured run keeps its budgets by keeping, byte for byte:
- its name, set, ticks, sync and seats;
- its client arguments;
- these file names.

Decision 8 pins this down.

**The rules that apply**
- D-V5L3RY3OGNJDL3DT: void before failed. On the reference machine a locked measurement is void unless it started at performance on AC.
- D-CBCY4M2MH23FPM7A: the budgets.
- D-NBONQOCRU2UWE2FN: refuse with no display.
- D-I3UKZSZE2QMU7C2C: the harness owns the run table, and `bundle_run_handles_every_run_in_the_harness_table` holds bundle-run to it.
- L-AMCQCTZTQQHZVAVO: guards count settle frames.
- PLAN Q4: guards come from content plus a margin.
- PLAN Q7: a signal ends a run as 128+n.
- L-N4C5LEJ6XSARLJVV: one shared integration test binary.
- AGENTS "Adding a test": FIFOs or lines, not sleeps; wall reads are marked.

## Design decisions

### 1. One word for each "settle"

Today "settle" names three things, and all three meet in frame-build:
- the gate's pre-stamp refusal step: `gate.rs` `Steps.settle`, `run_stamped`'s `settle` parameter, and the step name `"settle"` that its tests record;
- frame_run's result of that step: `Settled`, `settle_frame_run`;
- the client's `--settle`: a view that has settled.

"settle" keeps the client's meaning alone, the one players and content see. Rename:
- the gate step to `preflight`:
  - `Steps.preflight`;
  - `run_stamped(…, preflight, body, judge, …)`;
  - the name `"preflight"` that each order test's recorder pushes and asserts (`gate.rs:136,188,203,216,229,241,264,287`);
  - `gate_settle_refusal_…` → `gate_preflight_refusal_…`.
- frame_run's `Settled` → `Preflight`, `settle_frame_run` → `preflight`, and the locals `settled` → `ready`.

The content field `camera.check_settle_frames` and the client's "never settled in N frames" are the light check's own settle. They are content and log text, and they stay.

### 2. The measured definitions and the visit (Q1)

`FrameRun` gains fields. All of them are `'static` and `const`, as S7a's are:

```rust
pub struct FrameRun {
    pub set: &'static str,              // the default set
    pub length: Length,                 // the default: Ticks(n); step 2 adds Window
    pub sync: Sync,                     // frames::Sync: Synced clears vblank_mode, Unsynced sets it to 0
    pub shots: Shots,                   // Viewpoints (S7a's) or Eyes
    pub seats: &'static [&'static [&'static str]],
    pub server_args: &'static [&'static str],
    pub client_args: &'static [&'static str],
    pub settle: bool,                   // --settle on the windowed client: its guard counts the settle's waits
    pub on_work: OnWork,                // ByMode (ticks: REPORTED_ON_WORK_TIMINGS, window: none) or Only(&[..])
    pub beam_exposure: bool,            // decision 6
    pub gates: RunGates,                // None, Walk, Build, BuildsAsked (decision 5)
    pub arguments: Arguments,           // None, TicksSet (frame), Ticks (dig); step 2 adds TicksOrSet and Actors
    pub check: Option<Check>,
}
```

S7a's `ticks: u64` becomes `length: Length::Ticks(n)`. The 19 check runs set the new fields to S7a's behaviour: `Synced`, `Viewpoints`, no server arguments, no settle, `ByMode`, no beam exposure, no gates, no arguments.

**The 13 step-1 definitions**
These are spelled out as consts. Seat argument lists are written in full: frame-build's seven are seven literal slices, with seeds 3..9. Nothing is built at run time, so the spec test can compare each one with the shell's words. Values come from the shell, unchanged:
- `FRAME`: base, `Ticks(600)`, `Synced`, `Viewpoints`, no seats, `TicksSet`.
- `DIG`: base, `Ticks(600)`, `Synced`, `Viewpoints`, `--break-every 6 --place-every 10`, `BuildsAsked`, `Ticks`.
- `FRAME_PLAYERS`: frame-players, 600, `Unsynced`, `Viewpoints`, the seven seats.
- `FRAME_EYES`: frame-eyes, 600, `Unsynced`, `Eyes`, the seven seats, `--place-every 21 --break-every 30`.
- `FRAME_WALK`: frame-eyes, 600, `Unsynced`, `Eyes`, the seven seats, and client arguments exactly `--hold forward,turn-left --pace 0.3`, with no place or break flags (`frame-players.sh:104`), and `Walk`.
- `FRAME_BUILD`: frame-eyes (`frame-players.sh:118`), 600, `Unsynced`, `Eyes`, the server, seat and client arguments listed under Context, `settle: true`, `Only(&["mesh-job", "worker-job"])` and `Build`.
- `FRAME_BEAM_NIGHT`: glow, 600, `Synced`, `Viewpoints`, one seat with no arguments, `--hand 1`, `beam_exposure: true`.
- The six beam runs, all on 600 ticks with `Unsynced`, `Eyes`, the seven seats, `--hand H --place-every 21 --break-every 30` and `beam_exposure: true`. Their set is frame-eyes unless named (`frame-players.sh:136`):
  - `FRAME_BEAM`: H = 1;
  - `FRAME_BEAM_GLOW`: H = 0;
  - `FRAME_BEAM_NEAR`: H = 1, set frame-eyes-near;
  - `FRAME_BEAM_GLOW_NEAR`: H = 0, set frame-eyes-near;
  - `FRAME_BEAMS`: H = 1, each seat with ` --hand 1` appended;
  - `FRAME_BEAMS_COARSE`: as `FRAME_BEAMS`, set frame-eyes-coarse.

**The 2 step-2 definitions** (decision 4)
- `FRAME_UNSYNCED`: base, `Ticks(600)`, `Unsynced`, `Viewpoints`, no seats, no client arguments, `TicksOrSet`.
- `CROWD`: trial-actors, `Window`, `Unsynced`, `Viewpoints`, no seats, no client arguments, `Actors`.

**The run table**
- `Run::frames(name, def)` sets `measures: false`.
- Add `Run::measured_frames(name, def)`, with `measures: true`, keeping `drawn: true, recorded: false` as the 15 runs have today.
- Entries keep their order, so `runs --list` and the bundle-run test do not change.

**Arguments and the visit** (`run::dispatch`)
S7a refuses any word after a frames run's name. S7b instead hands the words to the definition's `Arguments`. Before the preflight, these resolve to an owned `Visit { set: String, length: Length, extra_client_args: Vec<String> }`:
- `None` takes no word.
- `TicksSet` takes `[ticks [set]]`.
- `Ticks` takes `[ticks]`.
- A tick count must be a whole positive number.

A bad count, an empty word, or a word too many exits 2 with the run's usage, before any run folder exists. This is intended tightening:
- `frame.sh`, `dig.sh` and `frame-unsynced.sh` ignored extra words (`dig 900 x` ran); they are now refused;
- `frame-unsynced ""` meant 600; it is now refused.

`frame 300 glow` names a set. `content_dir` refuses a set that does not exist (exit 1, preflight).

From here on, the visit drives the run, not the definition's defaults:
- `preflight` reads the content dir, and its `ClientTiming`, `ServerTiming` and `ViewTiming`, from `visit.set`;
- `compute_guards` takes `visit.length`;
- `client_args` writes `--ticks` from `visit.length`, and appends `visit.extra_client_args`;
- the server starts on `visit.set`.

This replaces every read of `def.set` and `def.ticks` in `frame_run.rs:141-180,272-295,356-410`. A run with no arguments gets the definition's defaults through the same `Visit`.

**Client arguments**
S7a's order, extended:
1. `--ui-clicks trust --shot <run_dir>/<name>.png`
2. `--viewpoint-shots <run_dir>/<name>-viewpoints` or `--eyes <run_dir>/<name>-eyes.png`
3. the check flags
4. the definition's `client_args`
5. `visit.extra_client_args`
6. `--ticks N`, in ticks mode
7. the address

The shell put `--ticks N` and `--content` first. The client reads its options by name, so the order is not behaviour. The spec test pins the harness's order.

**Shots**
- For `Viewpoints`, `run_window_client` removes and recreates the viewpoints folder, as S7a does.
- For `Eyes`, it removes the viewpoints folder and does not recreate it, as `frames_shoot` did. It passes the eyes path instead.

**Guards** (Q4)
The client's guard counts the waits that `visit.c` gives a visit (Context), on top of its stay:
- **Waits.** `waits = if visit settles { 4 } else { 2 }`. Then `client = client_guard(waits, T, stay)`.
- **Stay.** `stay = ticks_span(ticks, tick_hz) + camera_path + measure_span.unwrap_or(0)`, plus S7a's check-settle span for check runs.
  - `ticks` is `visit.length`'s ticks in ticks mode, and content's `visit.ticks` in window mode (20 in `content/local/client.ts:7`, under a second).
  - The three parts add up and do not overlap:
    - Without `--settle`, the visit becomes playable no later than its ticks' deadline (start + T + ticks), since hearing the ticks needs it to be playable (`visit.c:356`).
    - The camera path starts only once the visit is playable (`window_main.c:450-451`).
    - The measured window opens only once the camera holds the last viewpoint (`window_main.c:413-417`, `measure.h:8-24`).
  - S7a's `viewpoint_span` took the largest of the three, and becomes this sum. This only widens a guard: by the smaller of the ticks and the path, up to about 20 s on the frame-players sets. It matters most on a slow join (L-CXZSX7O7KT4JLZLZ).
- **Waits, renamed.** `guards.rs`'s `visit_span` and `client_guard` rename their `attempts` parameter to `waits`, documented as "the visit's waits on the server: join and leave, plus settle and its reset under `--settle`" (in place of "join/forget timeouts", `guards.rs:65-66`).
- **Headless clients.** They run the same `visit_step` (`client/src/headless_main.c:68-97`), so their visits leave too. In step 1, `run/client_test.rs` changes as follows:
  - Its whole-visit guards go from 1 wait to 2: the `client_guard` calls at `:188,287,330,386,433,508`, and the `visit_span` calls in its server guards at `:42,47,54,70,71`.
  - Its join-only spans stay at 1: `:52,53,69,384,505,506`. Each has a zero stay, and its client is crashed, killed or held seated before it would leave.

  The other callers of `visit_span`/`client_guard` keep their counts in this task:
  - `window_smoke.rs:48` and `window_play.rs:63,65`, which have the same missing leave;
  - `window_ui.rs:69-94`, which counts UI retries;
  - `window.rs:657,661`, test fixtures.

  Harvest records a backlog item to bring them to the same rule.
- **The eyes shot.** An eyes visit may stay up to `EYES_SHOT_BUILDLESS_MS` (2 s, `window_main.c:907`) after its ticks, waiting for a buildless moment to shoot. That is uncounted, and the 30 s margin covers it.
- **Server.** S7a's `server_guard` over the seats' join spans and the client's span `visit_span(waits, T, stay)`, plus the seats' grace.
- **Seats.** Each seat joins within `client_guard(1, T, 0)` and is then stopped by the run, as in S7a. A settling seat's settle happens after its join, while the run holds it, so its join guard does not change.

The 19 check runs share `compute_guards`, so their guards widen too: by T (30 s) for the leave, and by the ticks span added to the camera path. The guard test pins both. The shell's `120 + ticks` seconds is not kept.

**Judge**
`run_supervised` builds `JudgeOptions` from the definition and the visit:
- `mode` comes from `visit.length`;
- `sync`;
- `eyes` is `shots == Eyes`;
- `on_work` is resolved by mode;
- `beam_exposure`.

If the judge passes, the run's gates (decision 5) run on a `ClientReport` read from the same client log. A gate's failure goes through `frames::frames_fail`, now `pub(crate)`. Its exit (1) and its text (the reason, then the client's log) are therefore those of a frame gate's failure, as the shell's `frames_fail` gave.

### 3. Server arguments and sync, in command builders

- **`server::ServerOptions` gains `extra_args: &[&str]`.** They are appended after the arguments the server builds, as `env.sh#server_start` appends `server_extra_args`.
- **`window::WindowOptions` gains `sync: frames::Sync`.**
  - `Synced` keeps S7a's `env_remove("vblank_mode")`.
  - `Unsynced` sets `vblank_mode=0`.
  - The variable is Mesa's. It is set on the client's command only, never on the harness's own environment.
- **Extraction first.** `Server::start` (`server.rs:69-103`) and `WindowClient::start` (`window.rs:395-443`, which has `env_remove` at `:407`) both build their `Command` and spawn it in one function. Split each into `fn command(…) -> Command`, which builds the program, arguments and environment, and a `start` that calls it, then wakes the display and spawns.

`DISPLAY` is chosen only after the wake or the Xvfb start (`window.rs:425-439`). `WindowClient::command` therefore leaves `DISPLAY` to `start`, which sets it on the built command. The test of `command` checks `vblank_mode` and the arguments, not `DISPLAY`. `Assets::None` creates its folder while the command is built, so the test gives it a work folder.

Tests 10 and 11 call `command` and inspect the result. They spawn nothing.
- **Callers to update.**
  - `ServerOptions`, which pass `&[]` except in frame_run: `window_ui.rs:186`, `window_play.rs:75`, `window_smoke.rs:56`, `client_test.rs:114`, `server.rs:242` (its test), `frame_run.rs:365`.
  - `WindowOptions`, which pass `Synced` except in frame_run: `window_ui.rs:209`, `window_play.rs:133,180`, `window_smoke.rs:82,128`, `frame_run.rs:324`.

### 4. Window mode (step 2)

- **Length.** `Length::Window` joins `Length::Ticks(n)`.
  - `frame-unsynced` defaults to `Ticks(600)` on base. `Arguments::TicksOrSet` turns a numeric word into `Ticks(n)` on base, and any other non-empty word into `Window` on that set.
  - `crowd` is `Window` on trial-actors. `Arguments::Actors` takes `[actors]` and passes it through as `--actors N`. N must be a `u32`, as the client's flag is, and 0 stays accepted, as it was.
- **Guard.** No `--ticks` is passed. The client quits once its camera has reached the last viewpoint, its measured window has closed, and it has left. The guard is decision 2's formula, with no window constant:
  - `client = client_guard(2, T, ticks_span(visit.ticks, tick_hz) + camera_path + measure_span)`
  - `measure_span` is warm-up + 2 × `longest_ms`. That covers a view that takes up to `longest_ms` to be whole, then the warm-up, then a window of up to `longest_ms` (`measure.h:8-24`). Content's `MAX_MEASURE_MS` bounds it (`core/src/content/view.rs:35`).
  - The shell's 240 s constant goes, and the comment at `view.rs:33-38` is repointed to this guard.
  - A window run on a set whose last viewpoint has no `measure` would never close its window. Preflight refuses it with exit 1: "<set> has no measured viewpoint, so a window run of it never ends".
  - The 124 message names `MAX_MEASURE_MS` and `visit.timeout_ms`, as the shell's did.
- **Judge.** `Mode::Window` gives the judge's window-void reason (`frames.rs#judge_with`). On-work by mode resolves to none.

### 5. The run gates in Rust, on the strict reader

**`report.rs`**
`ClientReport::read` reads every line these gates read, and the settle lines, strictly. A line of a known kind that does not read is `broken(line)`, as the reader promises. Each kind keeps its first line, as the shell's `grep -m1` did.
- **`walk moving:` → `walk_moving: Option<WalkMoving>`.**
  - Fields: `path_m`, `ticks`, `words`, `counts: WalkCounts`, `steps_at_most`, `largest_correction_m`, `rtt_ms`, `lead_ticks`, `clipped`.
  - `WalkCounts` holds `write_counts`' fields: eligible, comparable, corrected (on the wire, state only), unmatched (unshown, overtaken), stalls, fallbacks (entered, left, jumps), ring overflows, holes, fenced, too far, refusals, seeds, resets, steps.
  - The format's source is `capi/src/walk_report.rs#write_walk` and `#write_counts`.
- **`walk stationary:` → `walk_stationary: Option<WalkCounts>`.**
- The names `WalkMoving` and `WalkCounts` keep clear of capi's own `WalkReport`.
- **`settling walk moving:`, `settling walk stationary:`** → `settling_walk_moving` and `settling_walk_stationary`. They use the same parsers, after the `settling ` prefix.
- **`refetches:`, `settling refetches:`** → `Option<Refetches { chunks, columns, digests_differing }>` each. Both are optional. `refetches:` is missing whenever the measured window closed, and that is not a contradiction.
- **`settled: at server tick N, M ticks heard`** → `settled: Option<Settled { server_tick, heard }>`.
- **`builds: N asked of the server`** → `builds_asked: Option<u64>`.

`client/src/report.h`'s list of report lines and PILLARS row 82 name the new kinds.

The reader is shared, so the strictness reaches the trial's log reading too (`trial/logs.rs` through `ClientReport::read`). A malformed walk or settle line in a rung's log now fails the read instead of being skipped. That is the reader's promise.

**`frame_gates.rs`** (new, lib)
Pure functions over a `ClientReport`, each returning `Result<(), String>`. Their messages are the shell's, word for word. A path is printed `{:.3}`, as `write_walk` prints it.
- **`walk(report, least, least_path_m)`.** `least` is the visit's ticks / 10, which is 60 at 600. `least_path_m` is 1. It checks:
  - there is a walk moving line;
  - its path is greater than 1 m;
  - comparable and steps are each at least `least`;
  - the `pump`, `actors-script` and `frame` timings each counted at least `least`.
- **`build(report)`.** It checks that builds were predicted, with judged landed ≥ 1, outcomes landed ≥ 1 and overlays ≥ 1.
- **`builds_asked(report, out)`.** Without a `builds:` line, it fails with "the client reported no `builds:` line": that is dig.sh's failure, said. With one, it writes `builds: N asked of the server` to the run's `out`, as dig's `grep` printed it.

It is the gate, not the judge's headline lines, that prints `builds:`. That leaves every other run's summary as it is.

**capi** (`capi/src/walk_report.rs`)
- `walk_report_text_satisfies_frames_walk_gates` and `builds_report_line_satisfies_frames_build_gates` stop sourcing `frame-players.sh` through `bash -euc`. They read the real report text with `ClientReport::read` and call `frame_gates::walk` and `build`. They are renamed `…_satisfies_the_walk_gate` and `…_satisfies_the_build_gate`.
- `builds_report_line_matches_frames_judge` keeps its name; renaming it belongs to B-VR2RH7FYQZKDBDNW. Its walk assertions (`:609-610`) change from comparing raw lines to comparing the parsed `WalkMoving` and `WalkCounts` fields with the values `write_walk` was given: path, ticks, words, each count, steps at most, largest correction, round trip, lead and clipped.
- capi already dev-depends on the harness lib (`capi/Cargo.toml:34`).

**PILLARS** rows 83-84 name `tools/harness/src/frame_gates.rs#walk` and `#build`, in place of the shell functions.

### 6. Beam exposure is the definition's, not the name's

`frames.rs#gates` asks for `REPORTED_EXPOSURE` when `options.name.starts_with("frame-beam")`. That prefix matches the six beam runs and `frame-beam-night`. Make it `JudgeOptions.beam_exposure: bool`, which those seven definitions set. It is the same set of runs, stated where the run is defined. S7a's runs and window-play pass `false`.

### 7. The trial driver's rungs (step 2)

**`trial/rung.rs`**
`Script { file, … }` becomes `Rung { program: Program, arguments, environment, name, log, server_log }`, with `Program::{Harness, Script(&'static str)}`. The rung table `rung(kind, value) -> Rung` stays a pure function:

| Kind | Program | Arguments | Logs |
| --- | --- | --- | --- |
| Actors | `Harness` | `run crowd <n>` | `crowd-client.log`, `crowd-server.log` |
| View | `Harness` | `run frame-unsynced trial-view-<m>` | `frame-unsynced-client.log`, `frame-unsynced-server.log` |
| Players | `Script("world.sh")` | `--ignored players_limit`, with `MORK_TRIAL_PLAYERS` | `world.log` |

The log names are those the harness run writes. Rung folder names are unchanged.

`Runner::spawn` resolves `Harness` to `std::env::current_exe()` and `Script` to `<root>/scripts/<file>`. It hands that program to `trial supervise <ended> <program> <arguments…>`. `supervise` takes a program path where it took a script path, and runs it the same way. The measurement lock's descriptor is still inherited, so a rung under deploy finds itself measured.

**Tests**
- `trial::rung::tests::the_rung_table_runs_the_harness_for_crowd_and_frame_unsynced_and_world_sh_for_players`, written first. It asserts each row of the table above. It also asserts that `spawn`'s resolution gives `current_exe()` for `Harness` and `<root>/scripts/world.sh` for `Script`, through a `fn program(&self, rung) -> PathBuf` split out of `spawn`.
- **`tests/trial.rs`** stays end to end over the built binary, on the **players** trial, whose rung is still a script. It has a stand-in root:
  - A test-local `trials.json`: `{"players": {"rungs": [1, 2, 3], "limits": {"server": "scenario"}}}` under `trials`, a `budgets` list, and no `scenarios` key. The players limit must be `"scenario"` (`plan.rs:438-444`), and `scenarios` is optional (`plan.rs:278,574`).
  - A stand-in `scripts/world.sh` that reads `MORK_TRIAL_PLAYERS` and writes `world.log` in the shape of `logs.rs:631`'s fixture: `test players_limit ...`, a `players:` line shaped like `REFERENCE_PLAYERS` (`logs.rs:623`), then the verdict, then `ok`.
  - A players rung is judged by its own `trial:` line, not by its figures (`logs.rs:417-437`). The stand-in prints `trial: holds` below the top rung and `trial: breaks world.tick <said>` at it.
  - The stand-in is void once (exit 3) at the middle rung, and leaves a `setsid` sleeper at the bottom rung, as the view stand-in does today.

  The test asserts the same things as today: the rung folders after Ascend, Narrow (with the void rerun) and Confirm, the sleeper reaped, and `report.json`'s limit.

The two harness rungs are proven by the rung table test and by their own runs' tests. The plan's "through the driver's library entry" is met without a library entry or a test-only variable.

### 8. What keeps each measured run's name, arguments and budgets

- **Names.** The table entries keep their names. In `bundle-run.sh`:
  - the four runs that take arguments (frame, frame-unsynced, crowd and dig) get the arm `script=""; set -- run "$run" "$@"`;
  - the eleven frame-players runs get `no_arguments "$@"; script=""; set -- run "$run"`.

  `bundle_run_handles_every_run_in_the_harness_table` holds the arms to the table.
- **Arguments.**
  - `harness run frame 300`, `frame 600 glow`, `dig 900`, `crowd 30` and `frame-unsynced trial-view-64` mean what the scripts meant.
  - `frame-players.sh <case>` and `bundle-run frame-<case>` become `harness run frame-<case>`.
  - The spec test and the argument tests pin these.
- **Logs and stamps.** The file names in Context are the shell's.
  - `scenarios.sh`'s drawn parts call `harness run <part>` for `frame-unsynced`, `frame-players` and `frame-eyes`. `world` and `ui-screen` keep their scripts.
  - Inside `bundle-run`, `scenarios` and `trial` the measurement lock's descriptor is inherited. `wait::run_wait` finds the run measured and goes on at once, as `budget_run_wait` did.
- **Budgets** are `trials.json`'s, unchanged. `harness scenarios judge` and `trial/logs.rs` read the same files.
- **Deploy.** `mise run deploy <unit> <run>` runs `bundle-run.sh <run>`, which runs the harness. A bundle already carries the harness binary and `measure.env`. Nothing in deploy changes.
- **CI.** The Scenarios step's `mise exec -- scripts/crowd.sh 30` becomes `mise run harness -- run crowd 30`, and its comment drops "crowd.sh". No other measured run is in CI.
- **mise.** `mise-tasks/frame` sources `scripts/env.sh` and calls `harness run frame "$@"`, as `mise-tasks/harness` does. It keeps `depends=["build"]`.

## Tests

`cargo nextest`, with the harness's shared integration binary (L-N4C5LEJ6XSARLJVV). No sleeps and no wall-time assertions. Use FIFOs or lines for order, and add `// wall:` marks on any wall read.

**Written first and seen to fail** (step 1 unless marked)
1. **`run::gate::tests`, the order tests.** Their recorders push and assert `"preflight"` in place of `"settle"`. They fail until the rename.
2. **`run::frame_run::tests::all_measured_frame_run_definitions_match_their_specification`.** For each of the 13 runs (15 in step 2) it checks:
   - the expected client argument vector, server arguments, seats, sync, shots, settle, on-work, gates and `beam_exposure`;
   - from the table: `measures: true`, `drawn: true`.

   It fails against S7a's definitions.
3. **`run::frame_run::tests::run_arguments_resolve_or_refuse`**, a table test:
   - `frame` → base 600; `frame 300` → base 300; `frame 300 glow` → glow 300;
   - `frame x`, `frame ""` and `frame 1 a b` → usage 2;
   - `dig 900` → base 900;
   - `frame-players extra` → usage 2;
   - step 2: `frame-unsynced` → base `Ticks(600)`; `frame-unsynced 300` → `Ticks(300)`; `frame-unsynced trial-view-64` → `Window`; `frame-unsynced ""` → usage 2;
   - step 2: `crowd` → no `--actors`; `crowd 30` → `--actors 30`; `crowd 0` → `--actors 0`; `crowd x` and `crowd 1 2` → usage 2.
4. **`run::frame_run::tests::a_visit_guard_counts_its_waits_and_a_settled_one_two_more`.** With T = 30 s, the ticks span and the camera path, it checks:
   - FRAME_EYES' client guard is `2T + ticks_span + camera_path + margin`;
   - FRAME_BUILD's client guard is exactly 2 T more than FRAME_EYES', because frame-build alone settles;
   - each server guard stays above its client's.

   S7a's `guard_derivation_counts_check_settle_frames_and_keeps_server_above_client` is updated to 2 waits, and to the ticks span added to the camera path. client_test's guard expectations, if any test pins them, are updated to 2 waits too.
5. **`window::tests::a_visit_stay_adds_ticks_path_and_measured_window`.** The stay is `ticks_span + camera_path + measure_span` when the last viewpoint measures, and `ticks_span + camera_path` when none does.
6. **`run::frame_run::tests::window_mode_guard_and_refusal`** (step 2):
   - the window client's guard is `2T + ticks_span(visit.ticks) + camera_path + measure_span + margin`;
   - a set with no measured viewpoint is refused in preflight with exit 1.
7. **`report::tests::reads_walk_settling_refetches_settled_and_builds_asked_strictly`.**
   - Real lines from `write_walk`'s format and from `window_main.c`'s and `visit.c`'s `printf`s read into their fields.
   - A malformed line of each kind is `Err(broken)`.
   - With two `walk moving:` lines, the first is kept.
   - A log with no `refetches:` reads.
8. **`frame_gates::tests`.** Each gate passes a good report, and fails each condition with the shell's exact message.
   - The walk: a path of exactly 1 m fails ("at most 1 m"); counts of exactly `least` pass.
   - `builds_asked` writes the line to `out`, and fails without it.
9. **`frames::tests::beam_exposure_is_asked_by_the_definition_not_the_name`.** A `frame-beams` name with `beam_exposure: false` passes without exposure lines. A non-beam name with `true` fails without them.
10. **`window::tests::unsynced_client_command_sets_vblank_mode_zero`**, through `WindowClient::command`. `Unsynced` sets `vblank_mode=0`. `Synced` removes it.
11. **`server::tests::extra_args_follow_the_built_arguments`**, through `Server::command`.
12. **`trial::rung::tests::the_rung_table_…`** (step 2, decision 7).

**Existing tests that change**
- `run::frame_run::tests::all_nineteen_frame_run_definitions_match_their_specification` (`frame_run.rs:563-570`) counts every `How::Frames` entry and asserts `!measures` for each. It narrows to the 19 check runs: it filters the table on `How::Frames` with `measures == false`, and is renamed `all_nineteen_check_run_definitions_match_their_specification`. Test 2 is its sibling for the measured runs.
- `dispatch_refuses_script_runs_and_extra_arguments` (`frame_run.rs:631`) uses `frame` as its Script entry, and `frame` now takes arguments. Point its Script case at `world`, and keep its frames-run refusal on `doll-grounded extra`.
- capi: `walk_report_text_satisfies_the_walk_gate`, `builds_report_line_satisfies_the_build_gate` and `builds_report_line_matches_frames_judge` (decision 5).
- `tests/trial.rs`, on the players trial (decision 7, step 2).
- `tests/checkout.rs#bundle_run_handles_every_run_in_the_harness_table` is unchanged, and must hold.

**Integration tests in `tests/supervise.rs`** (measure-test's `started` cases, moved)
Each case is made measured, so a verdict is reached and is deterministic:
- The test process takes an exclusive flock (`std::fs::File::lock`) on a file in its work folder and passes it as `MORK_MEASURE_LOCK`. `lock::held` counts an ancestor's exclusive lock (`lock.rs:54-77`), so the run is measured and `run_wait` returns at once, with no quiet wait.
- `MORK_DISPLAY=:0` and no software render, so the drawn run measures (`runs.rs:48-54`).
- Stand-in `xset` and `xrandr` come first on `PATH`.
- A stand-in `MORK_STAMP_SYS` tree has the governor at `powersave` (a locked run is void otherwise, `verdict.rs:131-133`), `firmware/acpi/platform_profile` and a `class/power_supply/<n>` mains supply (`machine.rs:85`).
- `TEST_OTHERS_PERCENT=100`, so the host's real load cannot void the verdict. The load share is read from `/proc/stat`, which cannot be stood in.
- `standin_frame_run_layout` takes a run name and set (`frame` on base) instead of fixing doll-grounded.

The cases:
- **`a_measured_frame_run_whose_server_does_not_start_is_void_before_its_failure`** (was `loaded … fail frame.sh 10`).
  - Setup: the stand-in server exits 1; `xset` reports the monitor on; the sys tree's profile is `balanced`.
  - Expected: exit 3. The verdict names the firmware profile. "did not start" is not reported as the run's failure.
- **`a_measured_frame_run_whose_display_does_not_wake_fails_after_its_verdict`** (was `listen frame.sh 10`).
  - Setup: the stand-in server listens; `xset` fails with "unable to open display"; the sys tree is at performance on AC.
  - Expected: exit 1. Stdout has the verdict ("the run held … exclusively", the power line) before stderr gives the wake's reason. The stamp is ended.
- **The seat-not-join case** (was `listen frame-players.sh players`) is not added. S7a's `frame_run_failed_seat_join_reports_exit_before_joining_and_ends_stamp` (`tests/supervise.rs:390`) proves the same order. The gate's order does not depend on the run, and the two cases above prove the measured verdict.

`gate_voids_failed_measuring_run_before_reporting_failure` stays as the in-process proof. `measure-test.sh` keeps its `started()` stand-in harness flow for play and ui-screen, and loses only the three frame cases (`:531-533`) and the `frame frame-players` names in its stale-log loop.

The plan's "measure-test's frames_run grep as harness integration tests" refers to the grep at `measure-test.sh:151-158`, which checks that frames.sh hands the judge its render path. In the harness, that hand-off is `gate.rs`'s `stamp_end(…, Some((client_log, &shot.render_path)))`, with `JudgeOptions.render_path` taken from the same `Shot`. S7a's `frame_run_failed_server_start_ends_stamp_headless_despite_stale_client_log` proves it. Step 2 deletes the grep together with `frames_judge`.

**Local runs** (software render, unmeasured), after each step
- Step 1: `MORK_SOFTWARE_RENDER=1 mise run harness -- run` with `frame 120`, `dig 120`, `frame-players`, `frame-eyes`, `frame-walk`, `frame-build` and `frame-beam`. Each passes, its stamp is ended, and its gates run.
- Step 2: `frame-unsynced 120`, `frame-unsynced trial-view-32` and `crowd 30`. A software window may close short; the judge reports that and does not judge it.
- No budget is judged under software render.

**Measured on the reference machine** (after step 2, before merge)
- **`mise run deploy <unit> scenarios`.** Every part passes and is not void, and `harness scenarios judge` holds every budget. `scenarios record`/`compare` must put the frame-unsynced, frame-players and frame-eyes figures within the spread of the pinned anchor 20261214T205359Z-scenarios. A part that differs past the spread is a regression to explain before merge, not a new anchor.
- **`mise run deploy <unit> frame-build`.** It passes its gates. Its settled-window figures must sit near frame-build-settled's closing numbers (34b685d3): 1 of 49 builds unjudged, wait max 8190 µs, worker latency p99 125 ms, 0 stalls.
- **`mise run deploy <unit> crowd` and `… dig`.** Each passes, is not void, and has its stamp ended at performance on AC.
- One rung of each harness trial (`trial-view`, `trial-actors`) is optional evidence, not a gate.

## Files deleted

- Step 1:
  - `scripts/frame.sh`, `scripts/dig.sh`, `scripts/frame-players.sh`;
  - the `frames_eyes` branch of `frames_shoot` in `frames.sh`;
  - measure-test's three frame `started` cases.
- Step 2:
  - `scripts/frame-unsynced.sh`, `scripts/crowd.sh`;
  - in `frames.sh`: `frames_run`, `frames_judge`, `frames_window_guard_seconds`, and the header text that describes them;
  - `frames.rs`'s `judge` CLI, with its `main.rs` `USAGE` line and tests;
  - `measure-test.sh:151-158`, the comment and the grep;
  - `measure-test.sh:464`'s comment.

After each step, the coder runs `rg` over `. .github` with `-g '!.work'` for each deleted script and function. No live reference may remain.
- Step 1: `frame\.sh`, `dig\.sh`, `frame-players\.sh`, `frames_walk_gates`, `frames_build_gates`.
- Step 2: `frame-unsynced\.sh`, `crowd\.sh`, `frames_run`, `frames_judge`, `frames_window_guard_seconds`, `frames judge`.

## Unchanged

- Seat and client arguments.
- `trials.json`.
- `harness scenarios judge`.
- `trial/logs.rs`'s code (its reads become stricter through the reader).
- `budget.sh`: its `budget_run_*` stay for scenarios, trial, bundle-run, ui-screen and play.
- `env.sh#server_start`: ui-screen and play use it.
- Deploy.

## Harvest seed: what the lead repoints at merge

Records outside this unit are not edited on the branch. At merge the lead repoints:
- **PLAN.md** (harness-process slice). Mark S7b done. Record the deviation: frames.sh keeps `frames_shoot`, `frames_seat`, `frames_seats_held` (with `frames_seats_playing`, `frames_seats_left_why`, `frames_fail`, `frames_named`), `frames_standing_ticks` and `frames_guard_base_seconds` for pitch, walkers, action and ui-screen until S8. Also record that S7b ran as two steps on one merge.
- **Decisions.**
  - D-CBCY4M2MH23FPM7A refs `scripts/frame.sh` and `scripts/frame-players.sh` → `tools/harness/src/run/frame_run.rs`.
  - D-NBONQOCRU2UWE2FN names frame.sh → `harness run frame`.
  - D-V5L3RY3OGNJDL3DT keeps its gate ref, `run/gate.rs`; check that no text names `frames_run`.
- **Learnings.**
  - L-IB7KYENKBAM3YMSW, L-UAXDMTRPDSF3CJYD, L-CXZSX7O7KT4JLZLZ, L-QJRSJPSAI3AV32QW and L-WUH27DMKJD4YXURQ name the moved scripts. Repoint them to the run names and `frame_run.rs`.
  - L-PSOF5UMZYB7BAXGD (`frames_seat`) stays: `frames_seat` stays until S8.
- **Backlog items naming the moved scripts:**
  - B-Z66SR4LIKVJH2G75: dig.sh → `run/frame_run.rs#DIG`;
  - B-N76FUYA3BOUDAMV3, B-HYBVQ3IN6YLZISO6, B-CIRWSNYZCCMJIJB7, B-U6JXC36C2ZSQVE4V, B-6PXRH67DW35AI4PP, B-TIMYKHMIKQH7BFTO, B-DA4DK4U6PXFMSSZW, B-RFY5V7LOMCFXGAT7, B-BCBM5NPZW5TPH7GH and B-NDUF6IGMNBTIMFDF;
  - B-VR2RH7FYQZKDBDNW: narrow it to what S7b leaves (Scope, Out).
- **Open units naming moved scripts:**
  - slice/predict-walk STATE and PLAN;
  - slice/test-shape DESIGN and review-design-1;
  - slice/avatar;
  - task/devtools-keys and task/devtools-tracer;
  - task/zombie-mob-calls, whose criterion "crowd.sh runs locally" reads as `harness run crowd` once S7b merges;
  - the project STATE.
- **A new backlog item:** the remaining callers of `visit_span`/`client_guard` (`window_smoke.rs`, `window_play.rs`, and the per-attempt counts in `window_ui.rs`) count each visit's leave as `waits`.
- **PILLARS Agreements** rows 82-84 are changed in-branch (Scope). The lead checks them at merge.

## Contradictions with the plan, as settled by review 1

1. **frames.sh keeps more than the plan allows until S8.** Accepted. The lead amends PLAN.md at merge (Harvest seed).
2. **The plan's library entry for the trial does not exist.** Accepted. The trial is proven on the players trial over the binary, and the harness rungs by the rung table test (decision 7).
3. **dig's `builds:` line is a gate the plan does not list.** Accepted. It is now `RunGates::BuildsAsked`, which prints the line (decision 5).
4. **S7b runs as two steps on one branch with one merge.** Accepted.
5. **The "loaded at the verdict" case.** It is reachable, through the held lock and the stand-in sys tree (Tests).

## Review 1, as resolved

- **M1, the trial proof.** Applied. `tests/trial.rs` runs the players trial with a stand-in `world.sh`, and a rung table unit test covers the harness rungs. The stand-in binaries and the "loaded" stamp source are gone.
- **M2, the settle guard.** Applied, with a corrected premise. The review says S7a counts two visit timeouts. It counts one (`frame_run.rs:146`, `client_guard(1, …)`). `visit.c` gives an unsettled visit 2 T (join with ticks, then leave) and a settled one 4 T (join, settle, the reset after settling, then leave). The guard now counts 2 and 4 waits, so frame-build's client guard is 2 T above frame-eyes'. That also fixes S7a's missing leave.
- **M3, two window stays.** Applied. There is one formula in both modes; after review 2's S2 it is `ticks_span + camera_path + measure_span` (decisions 2 and 4, tests 5 and 6).
- **M4, walk types.** Applied: `WalkMoving` and `WalkCounts`, first line kept, the capi assertions on parsed fields, and the path printed `{:.3}`.
- **M5, dig's `builds:` line.** Applied. `frame_gates::builds_asked` prints it and fails without it.
- **M6, the integration tests.** Applied: a held lock, a stand-in display, a stand-in sys tree, and `TEST_OTHERS_PERCENT=100` for the verdict's load limit only. The seat-not-join case is dropped as a duplicate of `:390`.
- **M7, two existing tests.** Applied: the nineteen-run test narrows to the check runs, and the dispatch test moves to `world`.
- **Shoulds.** All applied:
  - beam-night's flag;
  - command builders for tests 10 and 11;
  - the full caller lists;
  - the visit drives the run;
  - eyes shots and their path;
  - `frames_fail` made `pub(crate)`;
  - the extra callers (and the three files with no live reference dropped);
  - the argument tightening stated (with `crowd 0` kept accepted);
  - the trial reads more strictly, and `refetches:` is optional.
- **Nits.** Both applied: the zombie-mob-calls merge order (Is the split sound?), and the gate tests' recorded step name.

## Review 2, as resolved

Review 2 confirmed M2's corrected premise, found no Must, and is applied as follows:
- **S1, the trial stand-in.** It prints `trial: holds` below the top rung and `trial: breaks world.tick <said>` at it, after a `players:` line. The test-local `trials.json` is the minimal players plan (decision 7).
- **S2, ticks and path add up.** The stay is the sum `ticks_span + camera_path + measure_span`, in both modes. This only widens guards (decision 2, tests 4 to 6).
- **S3, headless clients' leave.** The lead's choice: client_test's whole-visit guards go to 2 waits in step 1, and the parameter is renamed `waits` with the new doc. The other callers get a backlog item.
- **S4, step-2 definitions.** `FRAME_UNSYNCED` and `CROWD` are spelled out.
- **S5, ambiguous definitions.** FRAME_WALK's exact client arguments are stated, and the sets of FRAME_BUILD and the beam runs are named (frame-eyes), with the seven seats on all six beam runs.
- **Nits.**
  - The count is fifteen.
  - `plan.rs:67,70` is now in step 1's callers.
  - `WindowClient::command` leaves `DISPLAY` to `start`.
  - The sys tree keeps `powersave`.
  - The eyes shot's 2 s is covered by the margin.
  - `dig` is now in the tightening list.
  - Step 2 waits for zombie-mob-calls to merge.

## Open questions

None left for the coder.

## Critical files

- `tools/harness/src/run/frame_run.rs`, `run/gate.rs`, `run/mod.rs`, `runs.rs`.
- `tools/harness/src/`: `frames.rs`, `report.rs`, `frame_gates.rs` (new), `server.rs`, `window.rs`, `trial/rung.rs`, `trial/plan.rs` (comments), `main.rs`, `lib.rs`.
- `tools/harness/src/run/`: `window_ui.rs`, `window_play.rs`, `window_smoke.rs`, `client_test.rs` (option fields).
- `tools/harness/tests/supervise.rs`, `tests/trial.rs`.
- `capi/src/walk_report.rs`.
- `client/src/report.h` (comment only).
- `scripts/`: `frames.sh`, `bundle-run.sh`, `scenarios.sh`, `measure-test.sh`, `trial.sh`.
- `mise-tasks/frame`.
- `.github/workflows/ci.yml`.
- `PILLARS.md`.
- The `content/sets/*.content.ts` headers, `players.ts`, `trial.ts`.
- `core/src/content/view.rs` (comments).
