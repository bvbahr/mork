# Design: frame-build judges builds made after the view has settled

Planned by Opus; carbon reviewed it twice (revise, then approve with one Should and two Nits, applied). Line citations are to main at 4610158d and S5 at 952407c1; S5 has since merged as a45f0812.

## Purpose

Step 4's measured frame-build run at af39b39c left 20 of 45 builds unjudged, with shown-slot waits of up to 2.25 s. The builder built from its first tick, so 38–53 % of its building happened during the join:
- `connect-to-playable` came at 9.2 s and `connect-to-near-meshed` at 12.1 s;
- worker-latency p50 was 1.9 s, with up to 8,976 tasks queued.

(Source: `/scratch/agent1/mork/U-QHM4TBWF5HEOY3EL/runs/frame-build/run/frame-build-client.log:23,30,31,38,62`.)

This task makes builders build only once the view has settled, and makes the run count only from then. A valid reference-machine run at rtt-100 then shows whether the unjudged builds and the waits came from the join. It is predict-build PLAN step 4 (`.work/slice/U-MTZREF7D7WPMUOWO-predict-build/PLAN.md:100-107`); the perf follow-up is B-YINKYJDCGP5NEBNM.

## Scope

**In**
- A settle gate for scripted builders: one `--settle` option in both mains, with the predicate in a new unit-tested `client/src/settle.{h,c}`.
- The visit's ticks counted from the settle, and the deadline to match.
- A C API call that clears the prediction counts, plus a mid-session `WalkReport::clear`.
- A `live` byte in `MorkPrediction`.
- The windowed client's report at the settle and at the end.
- `scripts/frame-players.sh`: the `build` case and its doc.
- Tests, and one local software-rendered repro as a data point.
- `frame-players.sh build` naming its on-work timings through S5's `--on-work` (decision 6).

**Out**
- The priority fix (B-YINKYJDCGP5NEBNM).
- Any other change to `scripts/frames.sh` or the harness.
- Moving frame-players into the harness (S7).
- frame-eyes, frame-walk, frame-players other than `build`, and the beam runs, with their scenarios baselines.
- Any change to scenario-world's code; it is only run.
- A measured window that tolerates edits (B-DA4DK4U6PXFMSSZW).
- Owner play and the owner sheet, which follow a passing run of this task.

## Context and constraints

**The two marks and the meshed count**
- `connect-to-playable` waits only for every view-distance chunk to be held (`client/src/visit.c:331-335`).
- `connect-to-near-meshed` waits only for the level-0 chunks (`visit.c:326-329`), with about 11,960 coarse chunks still queued.
- In scenario-world, a lone viewer still had a 2.01 s meshing tail after both marks (`/scratch/agent1/mork/U-QHM4TBWF5HEOY3EL/runs/scenario-world/run/world.log:79-90,102`).
- A chunk counts as meshed only when its mesh is current and not drawn from a shown slot (`core/src/replica.rs:854-856`). So edits keep knocking near chunks out of the count.
- Roof edits never touch a coarse chunk: coarse terrain starts at 48 m (`content/local/client.ts:9`) and building reach is 5 m.

**When building starts and the visit ends**
- The windowed builder builds whenever `playing(view)` (`client/src/window_main.c:414-417,662-675`).
- Seats 5–7 (`scripts/frame-players.sh:40-42`) build from their first tick (`client/src/headless_main.c:102-112`).
- Seats ask for `frames_seat_ticks = 1000000` (`scripts/frames.sh:174`) and are stopped by `process_stop` (`frames.sh:278`), so they never reach `headless_main.c:129`.
- A visit ends at `ticks_received >= ticks_wanted && playable` (`visit.c:336`). The join adds the ticks' time to the deadline (`visit.c:404-407`).

**Clearing counts today**
- These are all gated test-only, so C cannot reach them:
  - `CoreApi::clear_prediction_counts` (`capi/src/state.rs:1622-1628`);
  - `Walking::clear_counts` (`capi/src/walking.rs:122-134`);
  - `Predictor::clear_counts` (`core/src/predict.rs:669-674`);
  - `Replica::clear_shown_peaks` (`core/src/replica/shown.rs:308-312`).
- scenario-world calls the capi one (`server/tests/world.rs:1284-1285`) and never reads the walk report.
- A measured window clears with `mork_core_timings_clear`, `gpu_timer_restart` and an `app.exposure` reset (`client/src/measure.c:31-35`, `window_main.c:1221-1224`).

**The readers that match these lines**
- `frames_build_gates` reads the first `^builds predicted: ` line (`frame-players.sh:68-81`).
- `frames_judge` and `frames_gates` (`frames.sh:322,340-353`) match today by anchored grep and `grep -qF`. After S5 they match by line start, and the last line wins.
- `ui-script` had 4 samples in af39b39c, all during the load (`frame-build-client.log:52`).

**Rules that apply**
- PILLARS, "The core's C API is a contract":
  - flags cross as a byte;
  - every value-returning call carries `#[must_use = "…"]` (`scripts/header.sh:39-46`, L-RDP6KWSAT7XHW3CX);
  - the header digest is checked.
- D-GFA2WEPZTFD5MWA7: report lines are the core's. Counts that C prints itself follow the `queue:` precedent (`client/src/report.c:99-104`).
- D-PSG42SGCEEZ762OS: no allocation.
- L-IB7KYENKBAM3YMSW: a whole visit weighs the join in.
- L-YWYPHZCRLS5MYCWW: a process stopped by signal loses its unflushed output.
- AGENTS, "Adding a test": no wall-time assertions.

## Design decisions

### 1. The settled condition

**The predicate.** `bool settle_view_settled(const MorkView *view, bool near_meshed, bool playable)`, in `client/src/settle.c`, is true when all of these hold:
- `playable` and `near_meshed` (both latched);
- `world.view_distance_meshed >= world.near_meshed` and `world.view_distance_chunks >= world.near_chunks` (the subtraction guards);
- `view_distance_meshed - near_meshed >= view_distance_chunks - near_chunks` (every coarse chunk is meshed now);
- `view->prediction.live == 1`.

**Using it in a visit.** A visit given `--settle` calls the predicate in `listen_step`, after the existing marks (`visit.c:326-335`). The first time it holds, the visit:
- latches `visit->settled`;
- sets `visit->ticks_at_settled = view->ticks_received`;
- prints `mark connect-to-settled: <ms>` through `report_mark`, which flushes;
- prints `settled: at server tick <last_server_tick>, <ticks_received> ticks heard` through `visit_log_show`, which flushes.

`begin()` (`visit.c:11-31`) resets `settled` and `ticks_at_settled` for a retry.

**The `live` byte.** `live` is a new byte in `MorkPrediction` (`capi/src/walking.rs:22-38`). It is 1 when a build sent now would be judged by the replay.
- It comes from a new `Predictor::live()` = `fence == 0 && cursor.is_some() && len < REPLAY_RING`.
- `record` uses `let replayed = self.live() && !hole;` (`predict.rs:686`), so the two cannot disagree.
- A sequence hole still marks a build `Unjudged(Fallback)` before `lose` raises the fence (`predict.rs:703`).

**Why it is built this way**
- **Coarse meshed now, near meshed latched.** Requiring the whole view to be meshed (`measure.c:44-48`) can stay false for good under four builders (`frame-players.sh:28-31`). The coarse part is what drains the 2–3 s worker backlog, and edits at reach never change it. The near part was whole at least once; its re-meshing under edits is the workload being measured.
- **`playable`** keeps a set with no coarse chunks from settling before every chunk is held.
- **`live`** keeps the window from opening inside a fallback episode the join caused. Fallback cannot be read from the counts, because the seed counts an exit with no entry (`predict.rs:1082-1094`).
- **No time value.** The condition is all state. The only bound is the content's `visit.timeout_ms` (decision 3).
- **Build placement.**
  - `settle` goes in `unit_tested_sources` (`build.sh:44`, linked into the windowed client) and `headless_sources` (`build.sh:36`), not in `window_sources`, which would link it twice.
  - `settle_test` goes in `unit_sources` (`build.sh:47`).
  - `settle_checks()` is declared in `client/src/unit_test.h` and called from `unit_test_main.c`.

**Seats 5–7 take the same gate.**
- In headless, `dig_step` runs only when `!options.settle || visit.settled` (`headless_main.c:102-108`).
- In the `build` case, `--settle` is appended to every seat, in the loop that adds the impairment (`frame-players.sh:110-112`). It holds back only a builder's builds; walkers have none.
- So no builder builds into its own join, and the four-builder load runs on settled views.
- Seats join before the windowed client (`frames.sh:256-260`). Each seat's flushed `settled: at server tick T` line shows the lead whether the seats settled first.

**Other runs are unchanged.** Only `frame-players.sh build` passes `--settle`. Options refuse `--settle`:
- in a run for play (`options_for_play`);
- with a measured view, beside the `--ticks` refusal (`window_main.c:1435-1438`), so two clears never compete.

### 2. Clearing the counts at the settled point

In the windowed client, `settle_frame_begin` runs beside `measure_frame_begin` (`window_main.c:1221-1228`). At the first frame start after `visit.settled` it runs the steps below. That frame skips its `frame-interval` sample, like a window's opening. The windowed `dig_step` runs only after this (`app.settle_cleared`, in `play_controls`, `window_main.c:662-675`), so no build straddles the clear.

1. **Print the settling phase, prefixed `settling `.**
   - The core's walk report text, from `mork_core_walk_report`, with each line prefixed: `settling walk moving: …` and `settling walk stationary: …`.
   - A line C formats itself: `settling refetches: chunks <world.refetches>, columns <world.column_refetches>, digests differing <world.digests_differing>`. These fields already cross in `MorkWorldStats` (`core/src/replica.rs:104-119`).
   - A snapshot of those three counts.
2. **Clear the prediction counts.**
   - The new call, in `capi/src/ffi.rs` and exported by `pub use ffi::*` (`capi/src/lib.rs:20`):
     `#[must_use = "an error means the prediction counts were not cleared"] pub unsafe extern "C" fn mork_core_prediction_counts_clear(core: *mut MorkCore) -> MorkResult`.
     It goes through `enter` (null core → `BadArgument`), returns `Ok`, and calls `CoreApi::clear_prediction_counts`.
   - That method, `Walking::clear_counts`, `Predictor::clear_counts` and `Replica::clear_shown_peaks` lose their test-only `cfg`.
   - `Walking::clear_counts` also zeroes `Schedule::clipped`, through a new `Schedule::clear_clipped`.
   - `clear_prediction_counts` then recomputes `view.prediction` and calls the new `self.walk_report.clear(state, session, &view.player, &view.prediction)`.
   - `WalkReport::clear` is for mid-session use; `reset()` stays for fresh connections (`state.rs:1708,2056`). It starts from `*self = Self { last: *prediction, ..Self::new() }`, so a clear outside an open, placed session leaves no stale pose.
   - When the connection is Connected, the session Open and `player.tick != 0`, the clear also seeds:
     - `told_tick = player.tick`;
     - `told_at = player.told_position`;
     - `moving = horizontal_speed_of(player.velocity) > MOVING_SPEED`;
     - `moving_from_tick = moving ? player.tick : 0`.
3. **Clear the timings.**
   - `mork_core_timings_clear`, then `gpu_timer_restart`, then `memset(&app.exposure, 0, …)`.
   - Set `app.settle_frame = app.frames`.
   - The snapshots and `settle_frame` start at zero, and deltas use saturating subtraction. A visit that fails before settling prints whole-visit figures without underflow.

**What the end-of-run lines cover.** `cleanup` (`window_main.c:1369-1379`) prints each line once:

| Line | Covers |
|---|---|
| timings | the settled window |
| `untimed gpu frames: X of <app.frames - app.settle_frame>` | the settled window |
| `queue:` | still the whole visit (`window_main.c:1148-1152`, `core/src/workers.rs:71-75`), with a comment saying so |
| `walk moving:` / `walk stationary:` | the settled window |
| `builds predicted:` | the settled window |
| `refetches: chunks …, columns …, digests differing …` (new) | deltas since the settle |

**Why**
- **The join-phase walk lines and refetches are printed** because the settling/settled split is half the evidence.
- **The join-phase timings are not printed:** a `settling timing ui-script [` line would falsely satisfy today's substring check.
- **There is no join builds line.** The windowed client builds nothing before the settle, and a zero line would be the first `builds predicted:` that `frames_build_gates` reads.
- **One line each for every reader.** Today's anchored greps, today's substring checks and S5's line-start reader each find exactly one walk line, one builds line and one line per timing.
- **Clearing at a frame start, and holding builds until then,** keeps frames whole and keeps `sent >= judged`.
- **Little join work leaks into the window,** since requiring the coarse view to be meshed leaves almost nothing queued at the settle.

The UI's script runs at load, before the window opens, so `ui-script` has no samples after the clear. How frame-build's on-work list drops that row depends on which of this task and S5 merges first (decision 6).

### 3. Visit length

**The decision.**
- Under `--settle`, `VISIT_JOIN` sets `deadline_ms = now_ms() + visit_timeout_ms` instead of adding the ticks' time (`visit.c:404-407`). So the wait for the settle is bounded by the content's `visit.timeout_ms`, 30 s (`content/local/client.ts:7`).
- At the settle: `deadline_ms = now_ms() + visit_timeout_ms`, plus `ticks_to_ns(ticks_wanted, server_tick_hz) / NANOS_PER_MILLI` when `view->server_tick_hz > 0`, as the join's guard does (`visit.c:405-407`).
- The visit has heard its ticks once it has settled and `ticks_received - ticks_at_settled >= ticks_wanted` (`visit.c:336`).

**Why.**
- **The window always gets its full length.** `--ticks` stays `frames_standing_ticks = 600` (`frames.sh:62`, the count a p99 needs), now counted from the settle. That is 20 s of building at 30 Hz, about 45 windowed builds and about 2,500 frames, however long the join took.
- **A seat that never settles fails in time:** within `visit.timeout_ms` instead of about 9 h.
- **The script guard still covers the run.** It is `frames_guard_base_seconds + ticks` = 720 s (`frames.sh:65,224`), which covers join, settle (at most 30 s), ticks and leave.

### 4. What the run prints for the lead

**`frame-build-client.log`**
- `mark connect-to-settled:` and `settled: at server tick …`
- `settling walk stationary:` and `settling refetches:`
- For the settled window:
  - `builds predicted:`, with unjudged by cause (fallback / unready / crowded / full-frame / no-slot / table-full), waits N (total, max) and slots peak;
  - `walk stationary:`: stalls, fallbacks entered and left;
  - `refetches:`;
  - `timing edit-shown [wall]`, `timing worker-latency [wall]`, `timing frame`, `timing frame-interval` and `timing gpu`.
- `queue:` (the whole visit).

**`frame-build-seat-{5,6,7}.log`**: only `settled: at server tick T`. Seats are stopped by signal and print no end-of-visit lines.

### 5. Success criteria

**Code**

1. Each of these tests is seen to fail before its fix:
   - **`capi/src/state.rs`, mid-walk clear.**
     - Setup: a moving report, cleared mid-walk; then a post-clear `walk()` on the current tick; then one moving Actors frame on the next tick.
     - It asserts `moving_words == 1`, `ticks == 1`, `path_metres` equal to one step's path, `steps` equal to the post-clear steps, and `walk stationary:` `steps == 0`.
     - `clipped` reads 0 after the clear.
     - It fails against `reset()`.
   - **`core/src/predict.rs`, `live()` agrees with `record`.**
     - `live` is 0 before the seed, under a fence and at a full ring, and a build sent then is `Unjudged(Fallback)`.
     - `live` is 1 while the replay is live, and a build sent then is judged.
     - A `hole` build sent while live is still `Unjudged(Fallback)`.
   - **`capi/tests/c_api.rs`.** `mork_core_prediction_counts_clear` returns `BadArgument` for a null core and `Ok` for a live one, and zeroes `view.prediction.counts`.
   - **`client/src/settle_test.c`**, written first against a stub that checks only `near_meshed && playable`. The predicate returns:
     - false when the coarse chunks are not meshed;
     - false when `live == 0`;
     - false when `!near_meshed`;
     - false when `!playable`;
     - false, without wrapping, when `view_distance_meshed < near_meshed`;
     - true when near chunks are un-meshed after near was latched;
     - true when every condition holds.
2. These pass unchanged, with their `MorkPrediction` literals gaining `live` (`walk_report.rs:117` and `:444`):
   - `builds_report_line_matches_frames_judge`;
   - `builds_report_line_satisfies_frames_build_gates`;
   - `walk_report_text_satisfies_frames_walk_gates`;
   - `worst_case_reports_fit_their_bounds`.

   S5's harness tests, its `--on-work` unit test included, pass too.
3. The release build (`scripts/build.sh`) succeeds, which shows no test-only gate is left on the clear path. `scripts/header.sh` emits `MORK_NODISCARD` for the new call. `scripts/lint-c.sh` is clean, and the other-digest client of `harness run client-test` passes.
4. Budgets:
   - check and analysis each stay within 60 s;
   - `timeout 10m mise run test` stays within 151 s, with the Rust tests compared against main at merge;
   - the C unit step grows by milliseconds only. If it grows more, take a counted `suite-measure`.
5. A local `MORK_SOFTWARE_RENDER=1 scripts/frame-players.sh build` is a data point, not a measurement. It shows:
   - `connect-to-settled` and `settled:` in the client's log and in seats 5–7's logs;
   - exactly one `^builds predicted: ` line;
   - the gates passing.

   A local `frame-players.sh eyes` prints no `settled` line.

**Measured run**

6. **A valid run.** It is taken from this task's merge commit, on the reference machine at rtt-100. `mise run deploy <unit> frame-build`:
   - gives a verdict that is not void, with its gates passing;
   - prints `mark connect-to-settled`;
   - has each of seats 5–7 settle no later than the windowed client;
   - shows settled `builds predicted:` with `sent >= 30`.

   `mise run deploy <unit> scenario-world`, from the same commit, passes: exit 0, not void.
7. **The diagnosis is confirmed** when a valid run's settled-window lines show all four of these:
   - (a) `fallback + unready <= 3`, and `no-slot`, `table-full` and `full-frame` are all 0. `crowded` is reported but not bounded.
   - (b) the waits' max is under 100000 us.
   - (c) `walk stationary:` fallbacks entered is at most `refetches:` chunks.
   - (d) `walk stationary:` stalls is at most `10 × refetches: chunks` and at most 30, against 213 in af39b39c.
8. **The diagnosis reopens** when a valid run fails any one of 7(a)–(d), the exact complement of 7.

A run that is not valid judges nothing and is run again. The Harvest line sets the result against af39b39c's whole visit: 20/45 unjudged, waits max 2.25 s, worker-latency p99 2.75 s. The `settling` lines are context and decide nothing.

### 6. Scope against harness-process S5 and S7

This task starts after S5 has merged. S5's judge takes a repeatable `--on-work <timing>` that replaces its default on-work list, and `frames.sh#frames_judge` forwards each bare name in `frames_reported_on_work`.

- The `build` case of `frame-players.sh` sets `frames_reported_on_work='mesh-job worker-job'` before `frames_run`, and says why beside it. `ui-script` runs at load, before the settle, and both remaining timings still have work in the window: overlays and remeshes.
- Neither `tools/harness/src/frames.rs` nor `scripts/frames.sh` is touched.

**S7** (frame-players into the harness) carries:
- `--settle` for the windowed client and every seat in `build`;
- `--on-work mesh-job --on-work worker-job` on its judge;
- `frames_build_gates` with its logic unchanged, its doc saying the builds are the settled window's;
- a client guard of join + `visit.timeout_ms` for the settle + ticks + leave (S7's Q4).

`--settle` and the new lines are client C, so they hold under either runner.

### 7. Harvest seed

- [ ] perf: frame-build now reads builds, waits and frame time over a settled window: `connect-to-settled` (coarse view meshed, near meshed latched, replay live) plus 600 ticks. Before, it read a whole visit that was 38–53 % join.
  - Result on the reference machine at `<commit>`: settled `<sent>` sent, unjudged `<n>` (`<f>` fallback / `<u>` unready / `<c>` crowded), waits `<n>` max `<us>`, stalls `<n>`, fallbacks `<n>`, refetches `<n>`, edit-shown p95 `<ms>`, worker-latency p99 `<ms>`, frame p99 `<us>`.
  - Against af39b39c's whole visit: 20/45 unjudged, waits max 2.25 s, worker-latency p99 2.75 s.
  - Cost: one view byte, one C API call, zero allocations, no runtime change to the game.
  - Gap left: B-YINKYJDCGP5NEBNM.
- [ ] backlog: frame-eyes, frame-walk and the beam runs still read whole visits that include the join (L-IB7KYENKBAM3YMSW). Moving them to `--settle` changes their scenarios baselines, so it is a separate step, linked to B-DA4DK4U6PXFMSSZW.
- [ ] learning: playable and near-meshed are not a settled view. Coarse meshing drains for 2–3 s after both, and a build made in that time is judged against a worker queue seconds deep. Amend L-IB7KYENKBAM3YMSW's refs to the settled leg.

## Owner call

none

## Critical files

client/src/visit.c, client/src/window_main.c, capi/src/state.rs, capi/src/walk_report.rs, scripts/frame-players.sh
