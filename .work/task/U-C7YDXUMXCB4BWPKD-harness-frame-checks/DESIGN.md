# S7a design: the frame check runs move into the harness

Planned by Opus against main at f89bcb85, revised after review 1. Nothing has been written yet. This spec is the coder's only context besides the repo. Citations are `file:symbol`, or `file:line` at f89bcb85.

## Purpose

Five script families run the frame check and evidence runs. They are `scripts/doll-grounded.sh`, `glow.sh` (ten sets), `sky.sh` (four), `darkened.sh` (two, which pass by failing) and `coarse-look.sh` (two). Each one goes through `scripts/frames.sh#frames_run`, which chains these steps in shell:
- display refusal;
- the settle checks;
- the run wait;
- stamp begin;
- server, seats and window client;
- stamp end;
- `harness frames judge`.

S7a moves the stamped-run gate (D-V5L3RY3OGNJDL3DT) and a frames runner into the harness. Each of those 19 runs becomes an entry in the harness's run table, called by name as `mise run harness -- run <name>` (PLAN Q1, Q2). The five scripts are deleted. `frames_run` stays for the measured runs until S7b.

## Is the split sound?

Yes. No cut is needed. I checked every place a shared helper or a caller could tie the five families to the measured runs:
- **The run table.** All 19 entries are `measures: false, drawn: true, recorded: false` (`tools/harness/src/runs.rs:TABLE`). None is a measurement.
- **Trials.** None is a trial rung (`trials.json`, `tools/harness/src/trial/rung.rs`).
- **Scenarios.** None is a scenarios part. `scripts/scenarios.sh` runs world, frame-unsynced, frame-players, frame-eyes and ui-screen.
- **Other callers.** `mise-tasks/frame` runs only `frame.sh`. `scripts/measure-test.sh` names `doll-grounded` only as a table row and in a `gated_wait` case of the shell gate (`budget.sh`). Both stay, because the shell gate stays for the measured runs. Its `started` cases are for play.sh, ui-screen.sh, frame.sh and frame-players.sh, all left for S7b or S8.
- **The only callers of the five scripts** are:
  - the arms in `scripts/bundle-run.sh:66,71-74`;
  - the Scenarios step of `.github/workflows/ci.yml` and its comment (lines 125-161);
  - the content headers (`content/sets/*.content.ts`, `coarse-look.ts`);
  - the doc header of `frames.sh`;
  - records.
- **Code left dead in frames.sh.** After the move, nothing in shell sets `frames_check`, `frames_check_darken` or `frames_check_needs`. Only glow, sky and darkened set them. S7a deletes them from `frames_run`, `frames_judge` and the header. Everything else in frames.sh still has shell users (frame-players.sh, pitch, walkers, action, crowd, dig):
  - `frames_seats`, `frames_eyes`, `frames_server_args`, `frames_reported_on_work`, `frames_run_gates`;
  - `frames_shoot`, `frames_seat`, `frames_seats_held`.
- **No conflict with task/frame-build-settled** (U-TLC3F3CCFHLA7CND). It changes the client C, `capi/walk_report.rs` and the `build` case of `frame-players.sh`, and says it touches neither `frames.rs` nor `frames.sh` (its DESIGN §6). S7a touches neither the client C nor frame-players.sh.

## Scope

**In**
- `tools/harness/src/run/gate.rs` (new): the stamped-run gate. Its order is fixed in one function, and its core is testable with injected steps.
- `tools/harness/src/run/frame_run.rs` (new): a check-run definition type, the 19 definitions, and the runner over S1's `Server`/`Player`, S3's `WindowClient` and S5's `frames::judge`.
- `runs::Run` gains a "how it runs" field, and `run::dispatch` runs any table entry defined as a frame run.
- Small additions:
  - `server::Player::playing`;
  - `layout::Layout::client_identity(Variant)` and `server_identity(Variant)`;
  - `window::ViewTiming` reads `camera.check_settle_frames` and the viewpoint count (decision 4);
  - `process::reap_descendants` becomes `pub(crate)`, so the gate can reap before the stamp ends;
  - `frames::judge_with` becomes `pub(crate)`, for the in-process test of the gate;
  - `WindowClient` clears `vblank_mode`;
  - the `#[allow(dead_code)]` markers on `DisplayTarget::Real` and `from_env` are removed.
- Callers in the same merge: `bundle-run.sh` arms, the ci.yml Scenarios lines and comment, content headers, the frames.sh header, the docs of `runs.rs`/`frames.rs`, and `USAGE` in `main.rs`.
- Deletes: the five scripts and frames.sh's `frames_check*` code.
- Tests, listed below.

**Out (left to S7b)**
- frame, frame-unsynced, frame-players (`--settle` per frame-build-settled DESIGN §6), crowd and dig.
- Unsynced clients (`vblank_mode=0`), window-mode runs, `--eyes`, `--on-work`, and per-run gates (`frames_run_gates`).
- Server extra arguments (`ServerOptions.extra_args` for frame-build's `--link-*`). No S7a run passes any (`frames_server_args` is set only in frame-players.sh). S7b adds the field to `ServerOptions` and to the frame-run definition when frame-build moves.
- Deleting `frames_run`, `frames_judge`, the `harness frames judge` subcommand and its `--check`/`--need` flags. These flags have no shell user after S7a, but the CLI stays whole until S7b deletes it.
- The trial driver's rung table, `measure-test.sh`'s `started` cases, PILLARS rows 83-84 (frame-players), and the comments in `walk_report.rs`, `core view.rs`/`client.rs` and `window_main.c` that the PLAN Records table assigns to S7.

## Context and constraints

**What the shell does today: the order to keep** (`scripts/frames.sh#frames_run`, lines 141-205)
1. **Before the stamp, any of these ends the run:**
   - `display_needed`, exit 2 (`scripts/env.sh#display_needed`);
   - `content_dir` for the set, exit 1;
   - the guard;
   - vblank (synced: `unset vblank_mode`);
   - `--check-light [--check-darken X]` put before the client arguments;
   - `assets_needed`, exit 1 when `$assets_dir/.unpacked` is missing;
   - `mkdir -p "$run_dir"`, only now: a run refused above leaves no run folder, which `deploy.sh` and `measure-test.sh`'s `unbundled_refused` rely on;
   - `budget_run_wait <name>`, with no lock.
2. `harness stamp begin <run_dir>/<name>.stamp release $$ <client identity> <server identity>`.
3. `window_fresh` truncates the client log and sets `render_path=""`. A stale log naming a GPU must not make a failed start look like it drew, and a client that never started has no render path.
4. **Once the stamp has begun, every failure becomes a status and nothing exits.** The steps are:
   1. Server start, with sessions = seats + 1.
   2. Each seat: `player_join` with `--ticks 1000000` and its arguments.
   3. `frames_shoot`: the window client runs `--ui-clicks trust --shot <run_dir>/<name>.png --viewpoint-shots <run_dir>/<name>-viewpoints` (emptied first), then `--content <dir>`, then the check arguments, `--ticks N` and the address.
   4. On a 124 status, the guard message.
   5. If a seat left: `frames_seats_left_why`, and status 1 if it was 0.
   6. Stop the seats.
   7. `server_end`: wait if the status is 0, otherwise stop.
5. **Judge** (`frames_judge`): `harness stamp-end <stamp> $$ <status> <client_log> <render_path>`, then `harness frames judge …`. `render_path` is still `""` here when the client never started (`env.sh#window_client` sets it only once the display is up).

**The harness pieces to reuse**
- Stamp:
  - `tools/harness/src/stamp.rs:begin(root, file, profile, pid, identity_files)`. It writes the file with `fs::write` and creates no parent folder;
  - `verdict.rs:stamp_end(file, pid, status, Some((client_log, render_path)))`. It writes a headless stamp when the status is not 0 and the log has no `gpu ` line. The verdict after it (`verdict.rs:void_reasons`) reads a non-empty `render_path` as "the client drew", so `render_path` must be `""` for a client that never started.
- Wait: `wait.rs:run_wait(name, None, out)`. A run that measures nothing and has no lock returns at once.
- Judge: `frames.rs:judge(&JudgeOptions, out)` and `judge_with` (private today). It prints the stamp and the summary, runs the verdict first, then turns `client_status != 0` into the run's failure **and returns without running `frames::gates`**, then (status 0 only) checks the gates. `JudgeOptions.check` and `check_needs` feed `frames::check_light`. `JudgeOptions` has no `Default`, and `judge` does not fill in `REPORTED_ON_WORK_TIMINGS` for an empty `on_work_timings` (only the CLI's `frames::dispatch` does).
- Server and players: `server.rs:Server::start(ServerOptions)`, `Server::end(None)`, `Server::stop`, and `Player::join(layout, variant, log, player_dir, content, address, extra_args, guard)`. Its errors already say why ("exited before joining", "did not join within"). `Player` has no liveness check. Dropping a `Player` stops its group with `process::DEFAULT_GRACE` (2 s) before `SIGKILL`.
- Window client: `window.rs:WindowClient::start(WindowOptions{log, content, assets, display, args})` (it truncates its own log first, then wakes the real display or starts Xvfb, then spawns), `finish(deadline) -> (WaitOutcome, render_path)`, `DisplayTarget::from_env`, `wake_display`.
- Guards: `run/guards.rs` has `GUARD_MARGIN` (30 s), `visit_span(attempts, visit_timeout, stay)`, `client_guard(attempts, visit_timeout, stay)` (= `visit_span` + margin), `server_guard(&[spans], idle_timeout)` (= sum of the spans + idle + one margin), `ticks_span`, `ClientTiming::read` and `ServerTiming::read`. `window.rs:ViewTiming::read` and `viewpoint_span` take the longest of the ticks span, the camera path (holds plus travels) and the measured window. Note the two words: a **stay** is what the client stays for (no join timeout); a **visit span** is `visit_span(..)`, a stay plus its join timeouts. `server_guard` takes visit spans. `window_smoke.rs` and `window_play.rs` show the pattern.
- Supervision: `process.rs:Supervisor::run(body)` reaps leftover descendants (`reap_descendants`, private today) only when its guard drops, after `body` returns.
- Other:
  - `process.rs:Process::poll_exit` (private) is the non-blocking liveness poll. `Process::hold_alive` is not a liveness check to reuse: on a caught signal it stops the process and returns the signal's `Err`;
  - `sys.rs:caught_signal()` and `sys::signal_exit(n)` (128 + n, nothing said);
  - `report.rs:ClientReport::read`, whose `checks` are `CheckViewpoint::Judged{name, counts}` with a `"darker"` count, or `Unjudged{name}`. `parse_check_viewpoint` stops reading counts at `worst `, so it does not see a line's `: fails, <why>` tail;
  - the client (`client/src/window_main.c:check_frame`, `cleanup`) logs a failing judged viewpoint as `check: viewpoint <name>, … darker, worst …: fails, <why>`, where `<why>` is `a pixel drawn darker than the sim`, `no pixel judged`, `too many pixels skipped` or `a pixel in a chunk not held`. A failing viewpoint does not stop the flight: the client flies every viewpoint, logs its marks, timings and memory, and exits 1.
- Pattern to follow: `tools/harness/src/run/window_play.rs`.

**The rules that apply**
- D-V5L3RY3OGNJDL3DT: void before failed. Nothing ends a stamped run between its begin and its end. A start failure reaches the verdict, and a run whose client never ran is stamped as drawing nothing.
- D-XDQ52J3CWCCNGQVL: check runs judge settled frames.
- D-NBONQOCRU2UWE2FN: a drawn run with no display is refused (exit 2) unless `MORK_SOFTWARE_RENDER=1`. The verdict, which already exists, refuses a software renderer on a real display.
- PLAN Q4: guards come from content, not constants. Q7: a signal ends a run as 128+n, unjudged.
- L-N4C5LEJ6XSARLJVV: integration tests share the one test binary, `tests/supervise.rs`.
- AGENTS "Adding a test":
  - no wall-time assertions;
  - FIFOs or lines, not sleeps;
  - wall reads marked `// wall: guard` or `// wall: pace`.

## Design decisions

### 1. The gate (`run/gate.rs`)

The gate fixes the order once, so no run can reorder it:

```
settle()?                       // may end the run: refusals, missing content/assets/identity, guard read errors
fs::create_dir_all(run_dir)?    // only after every refusal: a refused run leaves no run folder
wait::run_wait(name, None)?     // may end the run (void at the wait)
if let Some(n) = caught() { return Exit(128+n) }   // a signal during the wait: nothing stamped, nothing said
truncate client log?            // before the stamp, so its failure cannot leave a begun stamp unended
stamp::begin(...)?              // a begin that fails ends the run: nothing is stamped yet
let shot = body()               // returns a status and a render path; never `?` out
reap()                          // process::reap_descendants: orphans (Xvfb's, wine's) end before the stamp does
if let Some(n) = caught() { return Exit(128+n) }   // Q7: unjudged, no stamp end, nothing said
verdict::stamp_end(stamp, pid, shot.status, Some((client_log, &shot.render_path)))?
judge(shot)                     // frames::judge: verdict first, then the failure, then gates
```

- **Testable core.** A struct of boxed steps (`settle`, `wait`, `truncate`, `begin`, `reap`, `end`, `judge`, `caught`) plus the run folder's path. The tests pass recorders that push step names into a `Vec`.
- **Reaping before the stamp ends.** `Supervisor::run` reaps adopted descendants only after its closure returns, which is after `stamp_end` has read the run's CPU ticks. PLAN's rule is that a stamped run reaps them before its stamp ends, so their CPU counts as the run's own. Make `process::reap_descendants` `pub(crate)` and pass it (with `process::DEFAULT_GRACE`) as the `reap` step. By the time `body` returns, every `Process` it started has been dropped, so only orphans are left to reap.
- **The body cannot escape.** It has type `FnOnce() -> Shot`, where `Shot { status: u8, render_path: String }`, so it cannot return an `Err` past the stamp.
- **Saying why.** Every failure inside the body prints its reason to stderr when it happens, with the log text the error carries. It sets the status to 1, or to the exit's own status. Then the gate goes on.
- **Quiet on a signal.** Once `sys::caught_signal()` is `Some`, the body skips its remaining steps and prints nothing more, so a `128 + n` exit keeps stderr empty (`sys::signal_exit`). An `Err` that a supervised wait returns because of a signal is not a failure to report. The supervisor already stops and reaps what is left.

### 2. Run definitions (Q1) and dispatch (Q2)

- **`runs::Run` gains `how: How`**, where `enum How { Script, Frames(&'static FrameRun) }`. Every current entry is `Script` except the 19, which are `Frames(&frame_run::<CONST>)`. `Run` stays `Copy`. `runs --list` is unchanged.
- **`FrameRun`** (all `'static`, `const`):

  ```rust
  pub struct FrameRun {
      pub set: &'static str,                 // compiled content set
      pub ticks: u64,
      pub seats: &'static [&'static [&'static str]], // one slice of headless-client args per seat
      pub client_args: &'static [&'static str],      // windowed client's extra args
      pub check: Option<Check>,
  }
  pub struct Check { pub needs: &'static [&'static str], pub darken: Option<&'static str> }
  ```

  A `const BASE: FrameRun` (300 ticks, no seats, no args, no check) lets each entry use struct update.
- **The definitions.** These must match the deleted scripts exactly. The `seats` column lists one entry per seat:
  - `const IDLE: &[&str] = &[];` is the arguments of one seat that only stands there. A table cell `IDLE` means `seats: &[IDLE]`, one idle seat. Do not write `seats: IDLE`: that is zero seats.
  - `--hand 1`, IDLE means `seats: &[&["--hand", "1"], IDLE]`, two seats.
  - `none` means `seats: &[]`, no seat.

| run | set | ticks | seats | client args | check needs | darken |
|---|---|---|---|---|---|---|
| doll-grounded | doll-grounded | 300 | IDLE | none | no check | none |
| glow, glow-unlit | = name | 300 | IDLE | none | glow: carried actors; glow-unlit: actors | none |
| glow-cave, glow-cave-unlit | = name | 300 | `--hold forward --pace 0.3` | none | glow-cave: carried actors; glow-cave-unlit: actors | none |
| glow-cave-day | glow-cave-day | 600 | `--hold forward --pace 0.3` | none | carried actors | none |
| glow-hand | glow-hand | 300 | `--hand 1` | none | carried actors | none |
| glow-beam | glow-beam | 300 | `--hand 1`, IDLE | none | beamed actors | none |
| glow-beam-coarse | glow-beam-coarse | 300 | `--hand 1`, IDLE | none | beamed coarse-beamed actors | none |
| glow-beam-own | glow-beam-own | 300 | none | `--hand 1` | beamed actors | none |
| glow-beam-own-coarse | glow-beam-coarse | 300 | none | `--hand 1` | beamed coarse-beamed actors | none |
| sky-day, sky-night | day, night | 300 | none | none | lit | none |
| sky-day-enclosed, sky-night-enclosed | day-enclosed, night-enclosed | 300 | none | none | (none) | none |
| darkened-terrain | day | 300 | none | none | (none) | terrain |
| darkened-actors | glow | 300 | IDLE | none | (none) | actors |
| coarse-look-48, -32 | coarse-look-48, -32 | 1200 | IDLE | none | no check | none |

  "(none)" means the run checks the light but needs nothing in particular (`Check { needs: &[] }`).

  Before relying on the table, the coder re-reads `scripts/glow.sh`'s `case` blocks and settles any difference in favour of the script. In particular, check that glow-unlit and glow-cave-unlit fall into the default "actors" needs.
- **Dispatch.** `run::dispatch` gains a last arm: `[name] if let Some(Run{how: How::Frames(def), ..}) = runs::find(name)` calls `frame_run::run(name, def, out)`. Every other name, and extra words after the name, give `Exit::usage()`. `main.rs` `USAGE` gains `run <frame check run>`.

### 3. The runner (`frame_run::run`)

**Settle, before the stamp.** Each step ends the run with the shell's words.
1. **Display.** `entry.drawn && MORK_DISPLAY is empty && MORK_SOFTWARE_RENDER != 1` gives exit 2: "`<name>` draws on a real display: set MORK_DISPLAY, or MORK_SOFTWARE_RENDER=1 for a software run".
2. **Content.** `layout.content_dir(set)` (as `window_play.rs` uses it). Its error is already the shell's words ("no content set `<set>` in …: content.sh compiles it"); exit 1 with it.
3. **Timings and guards.** Read `ClientTiming`, `ServerTiming` and `ViewTiming` and compute the guards (decision 4).
4. **Assets.** When `layout.assets_dir()/.unpacked` is missing, exit 1 with "`<name>`: no unpacked assets in …; mise run assets unpacks them".
5. **Identity files.** `layout.client_identity(Variant::Linux)` and `layout.server_identity(Variant::Linux)`. Both are new, take a `Variant`, and mirror `env.sh#client_identity`/`server_identity` for all three variants (`client_identity` is `variant_dir(v)/identity`; `server_identity` is the folder of `server_binary(v)` plus `/identity`, so Windows's is under `x86_64-pc-windows-gnu/release/`). `stamp::begin` reads them.

The gate then creates `layout.run_dir` (decision 1). Nothing before this point creates it, so a refused run leaves no run folder.

**Body.** All paths are in `layout.run_dir`: `<name>-server.log`, `<name>-seat-<i>.log` with player dir `<name>-seat-<i>-player` (as `env.sh#player_folder` names it), `<name>-client.log`, `<name>.png`, `<name>-viewpoints/` (emptied, then created). Seats are numbered from 1: `i` runs over `1..=seats.len()`, as `frames.sh` numbers them.

The body starts with `render_path = String::new()` and a local `cause` of what set the status (see darkened, below). It checks `sys::caught_signal()` before each step and stops, saying nothing, once it is `Some` (decision 1).
1. `Server::start` with sessions = seats + 1, temporary data, and the server guard.
2. Each seat: `Player::join(…, &[seat args…, "--ticks", "1000000"], join_guard)`. The first failure skips everything after it.
3. If all started: `WindowClient::start` with `Assets::Default`, `DisplayTarget::from_env()` and args `--ui-clicks trust --shot <png> --viewpoint-shots <dir>`, then `--check-light [--check-darken X]` when checked, then `client_args`, `--ticks <N>` and the address. `WindowClient` adds `--content`/`--player` itself. Then `finish(client_guard)`.
   - A start that fails (the real display's wake, Xvfb, the spawn) is status 1 with its message. `render_path` stays `""`.
   - Once started, `render_path` is the path `finish` returned.
   - A timeout gives status 124 and prints "the client outlived its guard of `<s>` s". (`client_guard` already counts `visit.timeout_ms`, so the shell's question about it no longer applies.)
   - An exit maps to a status this way. `ExitStatus::code()` gives the code when there is one. A client killed by a signal (`SIGSEGV`, `SIGABRT`) has no code: use `128 + std::os::unix::process::ExitStatusExt::signal()`, or 1 if neither exists. Never `.code().unwrap_or(0)`, which would turn a crash into a pass.
4. If any seat is no longer `playing()`, print `frames.sh`'s `frames_seats_left_why` text ("a seated player left before the shots were taken, so the frames after it left lack it") and set status 1 if it was 0. Skip this step once a signal is caught: the supervisor may have killed the seat itself.
5. Drop the seats; dropping stops them. Then `server.end(None)` if the status is 0, otherwise `server.stop()`. A server end that fails prints why and takes its status.
6. Return `Shot { status, render_path }`. Never make up a render path for a client that did not start. `env.sh#window_fresh` leaves it `""`, the verdict reads a non-empty one as "the client drew", and S7b's measured runs (`measure-test.sh`'s `started` cases) depend on that.

**`Player::playing(&mut self) -> bool`** polls without blocking (make `Process::poll_exit` `pub(crate)`, or add a `Process::running` beside it): true while the process has not exited. Do not build it on `hold_alive(Duration::ZERO)`: on a caught signal that stops the seat and returns `Err`.

**`WindowClient` stays synced.** `WindowClient::start` calls `command.env_remove("vblank_mode")` (shell: `unset vblank_mode`). S7b adds an unsynced option. Window-smoke, window-ui and window-play are unaffected: none of them sets the variable.

**Judge.** `frames::judge(&JudgeOptions{ name, stamp, client_status, client_log, server_log, mode: Mode::Ticks, sync: Sync::Synced, render_path, eyes: false, check: def.check.is_some(), check_needs: needs, on_work_timings: frames::REPORTED_ON_WORK_TIMINGS })`. Name the constant: `judge` does not fill in a default, and `&[]` would quietly skip the `mesh-job`, `worker-job` and `ui-script` gates. A status ≥ 128 that reaches the judge is a client killed by a signal, not a caught one (the gate already returned on those). It fails the run like any other failure.

**darkened passes by failing.** The shell grepped for any `darker` count. That is not enough. A darker pixel makes the client exit 1, so `frames::judge` returns at its `client_status != 0` early return and never runs `frames::gates`. Another viewpoint failing for another reason, a seat that left, or a missing report would then all pass under the darker count. So when `check.darken` is set, the run maps the judge's result this way:
- `Ok` fails, with "the light check passed a run whose `<x>` was darkened on purpose".
- An `Exit` whose status is 2, 3 or ≥ 128 passes through unchanged (all are failures).
- An `Exit` with status 1 becomes success, printing "darkened: the light check failed the run whose `<x>` was darkened" to `out` (stdout; the judge's `Exit` is discarded so the client log is not printed as a failure), only when **all** of these hold:
  1. The client's own exit set the status. The body records this in its `cause`, a local it captures by `&mut` (for example `enum Cause { None, Client, Other }`): the server, every seat and the window client started; the client exited 1 without timing out; and every seat was still `playing()`. The server is stopped (`server.stop()`, step 5, as `env.sh#server_end` does for a failed run) and is not part of this condition: waiting for a clean end after a client that exited 1 before connecting would hold the server for its whole guard.
  2. `frames::gates(&options, &client_text, &display, &window::display_refresh_hz, out)` passes on the client log, with the same `JudgeOptions` and `runs::env_display()`'s display. This covers the marks, timings, memory, untimed frames, `check_held` and `check_light`'s "every viewpoint shot was judged".
  3. The client log has a `visit-result OK` line.
  4. `ClientReport::read` has at least one `Judged` viewpoint with `counts["darker"] > 0`, and every `check: viewpoint ` line that carries `: fails, ` ends with `: fails, a pixel drawn darker than the sim`.

  Otherwise it fails with "the darkened run failed (status `<n>`), but not for a darker pixel alone: `<the first condition that did not hold>`", returned as `Err(Exit::fail(...))` (stderr, status 1), as the `Ok` branch's failure is. Keep this mapping a function of the judge's result, the cause, the client log text, and the display and refresh lookup it is handed, with no environment reads of its own, so Test 3 can drive it.

**Supervision.** The run executes under `process::Supervisor::run` as the other `harness run` runs do (see `window_play.rs:run`). The gate's `caught` is `sys::caught_signal`, and its `reap` is `process::reap_descendants`. The supervisor's own reap at the end then finds nothing left.

### 4. Guards from content (Q4)

- **The window client's stay.** `stay = view.viewpoint_span(ticks, tick_hz)`. A checked run adds `view.check_settle_span(SLOWEST_DRAWN_FRAME)`.
  - The camera path leaves out the settle frames the light check waits per viewpoint: `camera.check_settle_frames`, 120 in `content/local/view.ts`.
  - `ViewTiming` gains `viewpoints: u32` and `check_settle_frames: u32`, read from `view.json`. `check_settle_frames` is required, with no `.unwrap_or` fallback: the core's `CameraContent` requires it, so every compiled `view.json` has it, and a default would restate content in code (PILLARS). Add `fn check_settle_span(&self, frame: Duration) -> Duration` = `viewpoints × check_settle_frames × frame`. Update the synthetic `view.json` strings in `window.rs`'s tests (`view_timing_and_guards_derive_window_deadlines_and_play_hold`) to carry `"check_settle_frames":120`, and add a missing or non-integer case to `view_timing_rejects_malformed_view_json`. That test's five existing negative cases assert other fields' needles (`camera.viewpoints`, `hold_ms`, `measure.warmup_ms`, `measure.longest_ms`), so add `"check_settle_frames":120` to them too, keeping each case's failure its own field.
  - `SLOWEST_DRAWN_FRAME = 1 s`, declared in `run/guards.rs` beside `GUARD_MARGIN` with its reason. It is the slowest frame a software-rendered check run is allowed. A local llvmpipe glow run at 1280x720 had `frame-interval [wall]` p99 about 168 ms and max 186 ms, so 1 s is more than 5× the worst seen. Cite the figures in the comment, not a path: no host names or scratch paths in tracked files.
- **Client.** `client_guard(1, visit_timeout, stay)`.
- **Seat join.** `client_guard(1, visit_timeout, Duration::ZERO)`, as `client_test.rs`'s seated join does.
- **Server.** The server's guard is the visit spans it covers in order, plus its idle timeout (PLAN Q4: "not its session count times one visit"). Seats stand concurrently with the window client, so they do not multiply its stay:

  ```rust
  let mut spanned = vec![visit_span(1, client.visit_timeout, Duration::ZERO); def.seats.len()]; // each seat's join, in turn
  spanned.push(visit_span(1, client.visit_timeout, stay));                                      // the window client's visit
  if !def.seats.is_empty() { spanned.push(process::DEFAULT_GRACE); }                             // stopping the seats before server.end
  let server_guard = server_guard(&spanned, server.idle_timeout);
  ```

  `spanned` holds visit spans (with `visit_timeout`), never bare stays. Passing the stay alone would put a 0-seat run's server guard below its client's guard (stay + 10 s idle + 30 s margin against stay + 30 s timeout + 30 s margin).

### 5. Callers edited in the same merge

- **`scripts/bundle-run.sh`.** The arms for doll-grounded, sky-*, glow*, coarse-look-* and darkened-* keep their names and order (`checkout.rs:bundle_run_handles_every_run_in_the_harness_table`). Each becomes `no_arguments "$@"; script=""; set -- run "$run"`, as `client-test` does.
- **`.github/workflows/ci.yml` Scenarios step.**
  - Each `mise exec -- scripts/doll-grounded.sh`, `sky.sh X`, `glow.sh X` and `darkened.sh X` line becomes `mise run harness -- run <name>`, keeping the order and the set of runs (doll-grounded, sky-day, sky-night, sky-day-enclosed, sky-night-enclosed, glow, glow-unlit, darkened-terrain, darkened-actors).
  - Update the comment that names `scripts/darkened.sh` and "frames.sh judges no refresh".
  - `MORK_SOFTWARE_RENDER=1` stays.
- **`scripts/frames.sh`.** Delete `frames_check`, `frames_check_darken`, `frames_check_needs` and their doc. The header says the check runs live in `tools/harness/src/run/frame_run.rs`.
- **Comments.** The content headers that name the deleted scripts (the 15 files that `rg 'doll-grounded\.sh|glow\.sh|sky\.sh|darkened\.sh|coarse-look\.sh' content` lists) now name `harness run <name>`. Rewrap each header within its own lines, so every file keeps its line count. B-BCBM5NPZW5TPH7GH cites `content/sets/doll-grounded.content.ts:4,14` and `content/sets/glow-cave.content.ts:2` by line, and those references must stay true. Also update `runs.rs`'s TABLE doc, `frames.rs`'s module doc ("called by frames.sh until S7b") and the gate comment in `scripts/budget.sh:117-128`.
- **Final check.** `rg 'doll-grounded\.sh|glow\.sh|sky\.sh|darkened\.sh|coarse-look\.sh|frames_check'` over the repo, with `.github` searched explicitly, finds only `.work` history.

## Tests

**Written first and seen to fail:**
1. `run/gate.rs` unit tests, with recorders for the steps:
   - the order is settle → run folder → wait → truncate → begin → body → reap → end → judge;
   - a settle error, exit 2 or 1, creates no run folder and calls neither wait nor begin;
   - a void at the wait (exit 3) calls neither begin nor body;
   - a signal caught by the end of the wait gives 128 + n and calls neither truncate, begin nor body;
   - a truncate failure ends the run before begin, so no stamp is left begun;
   - a body with status 1 still calls reap and end, then judge with status 1, so a start failure reaches the verdict;
   - when `caught` returns `Some(15)` after the body, the result is 143, reap has run, and neither end nor judge runs;
   - the client log is empty when the body starts, even if it held `gpu llvmpipe` before.
2. **Void before failed, end to end in-process.** Run the gate with the real `stamp_end` and `frames::judge_with` (made `pub(crate)`) on a measuring entry, with a body status of 1. The result is exit 3, not 1.
   - Start from a **begun** stamp, `stamp::tests::begun` (it carries this machine's own governor and power, so `stamp_end` ends it cleanly on any host). Do not use `verdict::tests::judged_stamp`: it is already ended, and a real `stamp_end` on it appends a second set of `-after` lines and fails.
   - Make the verdict void through `judge_with`'s injected inputs, not the environment. For example, `others: &|| Ok(-1.0)` makes any CPU share by others too much (`verdict.rs:why_void`). Pick the display and software flag that make the entry measure (`Run::measures_in`). Unit tests run in parallel threads, so they must not set `MORK_STAMP_SYS` or other process-wide variables.
3. `frame_run` unit tests:
   - all 19 rows of the table above: set, ticks, seats (count and arguments), client args, needs and darken. Also the client argument vector built for glow-beam-own-coarse and darkened-actors. Ten of the runs are run by neither CI nor the local smoke criteria, so this assertion is their only guard;
   - for every `How::Frames(def)`, `content/sets/<def.set>.content.ts` exists in the checkout (`env!("CARGO_MANIFEST_DIR")` up to the repo root; L-WUH27DMKJD4YXURQ);
   - every `How::Frames` name is in TABLE and drawn, and no measuring entry is `Frames`;
   - `run::dispatch` gives `Exit::usage()` (status 2) for a `How::Script` name (e.g. `frame`) and for a frame run's name followed by extra words;
   - the darkened mapping, driven with client log text, a cause and a stub refresh lookup:
     - `Ok` gives a failure;
     - status 1 with `0 darker` gives a failure;
     - status 1 with `3 darker` on every failing viewpoint, the gates passing, `visit-result OK` present and cause `Client` gives success;
     - the same, but with a second viewpoint failing `: fails, no pixel judged`, gives a failure;
     - the same, but with a second viewpoint `Unjudged` (`check: viewpoint b never settled in 120 frames`), so `gates`' `check_light` fails, gives a failure;
     - the same, but with cause `Other` (a seat that left), gives a failure;
     - statuses 3, 2 and 143 pass through.
4. Guard derivation for a view with 4 viewpoints and `check_settle_frames` 120:
   - the checked client guard exceeds the unchecked one by exactly `480 × SLOWEST_DRAWN_FRAME` (4 × 120 frames, so 480 s);
   - the server guard is at least the client guard for 0, 1 and 2 seats, with `idle_timeout` (10 s) shorter than `visit_timeout` (30 s);
   - for 2 seats it equals `2 × visit_timeout + (visit_timeout + stay) + DEFAULT_GRACE + idle_timeout + GUARD_MARGIN`.
5. `server.rs`: `Player::playing` is true for a stand-in that is still running after `joined`, and false once it has exited.
6. `tests/checkout.rs`: `the_harness_layout_agrees_with_env_deploy_and_trial` gains `client_identity` and `server_identity` rows for linux, asan and windows against `env.sh`.
7. `window.rs`: the `ViewTiming` fixtures carry `check_settle_frames`, and a `view.json` without it (or with a non-integer value) is refused.

**Integration tests in `tests/supervise.rs`.** These run over stand-ins, copying `standin_client_test_layout` and `a_failed_server_start_says_why_with_its_log`, with `MORK_ROOT`, `MORK_OUT`, `CARGO_TARGET_DIR`, `MORK_RUN_DIR` and `MORK_STAMP_SYS` set.
- **Environment.** Each spawned harness `env_remove`s `MORK_DISPLAY`, `MORK_SOFTWARE_RENDER` and `MORK_MEASURE_LOCK` before setting its own, so the host shell's values cannot leak in.
- **`MORK_STAMP_SYS`** names a made-up machine in the test's folder: `devices/system/cpu/cpu0/cpufreq/scaling_governor` holding `powersave` (`machine.rs:governor`).
- **Fixtures.** They need:
  - a compiled `doll-grounded` stand-in set: `client.json`, `server.json`, and a `view.json` with `camera.travel_ms`, `check_settle_frames` and `viewpoints`;
  - an `assets/.unpacked`;
  - identity files that agree (`commit …/changes clean/name …`).
- `harness run doll-grounded` with neither `MORK_DISPLAY` nor `MORK_SOFTWARE_RENDER` exits 2, says why, writes no stamp file, and leaves `run_dir` absent (do not create it beforehand in this test).
- A server stand-in that exits at once (`MORK_SOFTWARE_RENDER=1`) exits 1. Stderr carries why and the server log's text, as `a_failed_server_start_says_why_with_its_log` checks for `Server::start`. The stamp file has an end that stamps the run headless, even though the client log written beforehand named a GPU.
- A seat stand-in that exits before `joined` exits 1 with "exited before joining". The stamp is ended.

**Unchanged:**
- `scripts/measure-test.sh`, whose cases stay for the shell gate and the measured runs (see "Is the split sound?").
- `main.rs:check_frames_dispatch` and `the_scripts_arguments_reach_the_commands_in_their_order`, since the `frames judge` CLI keeps its flags.

## Files deleted

`scripts/doll-grounded.sh`, `scripts/glow.sh`, `scripts/sky.sh`, `scripts/darkened.sh`, `scripts/coarse-look.sh`, and the `frames_check*` lines in `scripts/frames.sh`.

## Records to repoint at merge (the lead does this on main)

- **L-FH5GKM55Y3M6E3HQ:** the ref `scripts/glow.sh` becomes `tools/harness/src/run/frame_run.rs`.
- **B-7DFWEFYU63FJGLLT:** "scripts/glow.sh" becomes `harness run glow-cave-day`.
- **B-ZMJ5UBTQ43G7MLIE:** the note naming `doll-grounded.sh` becomes `harness run doll-grounded`.
- **D-V5L3RY3OGNJDL3DT:** add a ref to `tools/harness/src/run/gate.rs`.
- **Slice PLAN/STATE:** S7a done, and the S7 records row split into S7a (the above) and S7b (the rest).
- **Leave as history:** the project STATE log and `review-overarching-2026-12-11c.md`.

## Success criteria

1. Every test above passes, and the ones marked "written first" were seen to fail before their code.
2. `rg` finds no live reference to a deleted script or `frames_check*` outside `.work` history.
3. Locally, `MORK_SOFTWARE_RENDER=1 mise run harness -- run <name>` works for these runs:
   - doll-grounded passes;
   - sky-day passes;
   - glow passes;
   - darkened-actors passes by failing;
   - coarse-look-48 passes, with its shots in `<run_dir>/coarse-look-48-viewpoints/`.

   Each stamp is ended, and the verdict is printed before any failure.
4. CI is green, Scenarios included, running the same nine check runs.
5. Budgets:
   - check and analysis each stay within 60 s, with their local totals recorded before and after the change (PLAN's rule for every step);
   - `timeout 10m mise run test` stays within 151 s, with the Rust tests compared against main at merge (S5 merged at 92 s in CI and 113 s measured);
   - the new integration tests start no Xvfb and use no sleeps.

## Harvest seed

- [ ] perf: the check runs' gate and runner moved from shell to the harness. The suite's Rust tests at merge are `<n>` s against `<m>` s on main. CI Scenarios is `<s>` s against `<t>` s. Check is `<c1>` s against `<c0>` s, and analysis `<a1>` s against `<a0>` s. The runs are not measured, so this is cost only.
- [ ] learning (if it holds): a check run's client guard has to count the light check's settle frames per viewpoint. A software-rendered check frame can take about 190 ms (`frame-interval [wall]` max), which the camera path alone does not cover.
- [ ] S7b carries:
  - frame, frame-unsynced, frame-players (with `--settle` and `--on-work`), crowd and dig, through the same gate and runner;
  - `ServerOptions.extra_args`, unsynced, window mode and eyes;
  - deleting `frames_run`, `frames_judge` and `harness frames judge`.

## Owner call

None.

## Critical files

`tools/harness/src/runs.rs`, `tools/harness/src/run/mod.rs` (new siblings `run/gate.rs` and `run/frame_run.rs`), `tools/harness/src/run/guards.rs`, `tools/harness/src/frames.rs`, `tools/harness/src/window.rs`, `tools/harness/src/process.rs`, `tools/harness/src/server.rs`, `tools/harness/src/layout.rs`, `scripts/frames.sh`, `scripts/bundle-run.sh`.
