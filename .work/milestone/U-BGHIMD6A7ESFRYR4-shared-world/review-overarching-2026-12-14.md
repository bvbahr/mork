# Overarching review 46 (2026-12-14), range d1cd4de2..9150e86b

Scope: 15 first-parent commits on `main` touching 139 files (+4,945/-515), covering `slice/predict-build` task 1 sub-step 1 (`61a73bab`, per-seat `Builds` outcome datagram and `MIN_OUTBOX = 7`), per-commit `main` CI concurrency and records-only push skipping (`eb97d06c`), `slice/predict-walk` task 2 (`d0e41cac`, 8-manoeuvre cross-host step pin, stream-loss/edit/flight peer scenarios, `Sim::place`, distance-histogram evidence, and dropping `each-way-100`), overarching review 45 and its fix pass (`ec5eaeb9`, `e85552ff`), the start of `task/check-speed` (`b6f6502e`), priority-1 CI flake record `B-7CO75WAKE5XRBRJI` (`8ff26d9d`), and `slice/zombie` task 3 (`78aaf23b`, per-mob deterministic idle wander and chasing `jump_clears_step`). Read-only, from the repository at `9150e86b`, git history, `dev-proc`, and the supplied range, record, `servers.txt`, and suite inputs. Across Check 3's primary focus, client predicted walk (`core/src/predict.rs`, `capi/src/walking.rs`), server player walk (`server/src/pilot.rs`, `server/src/sim.rs#Sim::step_player`), and mob movement (`server/src/mobs.rs`, `server/src/sim.rs#Sim::step_mob`) all step through the single shared `core/src/movement.rs#step` (`step_seconds(tick_hz)`) and share `core/src/held.rs#{Held, applied_at}` for due-input folding and build boundaries, with all six cornerstones and all `refs:` paths and `#symbol`s resolving cleanly. No file edited, created or deleted; nothing built, run or measured by the reviewer.

**Findings: 0 Must, 6 Should, 1 Nit.**

## Findings

### 1. Should — `WanderContent` is accepted without `hunt` by `core` validation, while `server` mob tables and `world.mobs` hardcode every mob as a hunter

- **Check:** 1 and 3.
- **Evidence:**
  - `PILLARS.md:18–26` (*"a new entry that selects an existing mechanism needs no code edit... Content that is missing, unknown or out of bounds is an error at load, never a silent default at run time"*), cornerstone `D-3POLEMZNRYHNLS6C` (platform for more than one game), and `D-JVZKFAZKHJMQBQBJ` (*"each mechanism is a fixed-capacity table... A content kind selects mechanisms and their values"*) require mechanisms on a kind to compose independently or fail at load when an unsupported combination is authored.
  - In `78aaf23b` (`slice/zombie` task 3), `core/src/content/actors.rs:42–47,110–115` and `core/src/content/actors/validate.rs:119–135,143–155` model `wander: Option<WanderContent>` as an independent optional mechanism on `KindContent`: `KindContent::validate` enforces `hunt.is_some() => sight.is_some()` (`:121–123`) while accepting a passive kind with `wander: Some(...)` and `hunt: None` (and `sight: None`).
  - By contrast, `server/src/mobs.rs:224–234` (`struct Mob`) stores non-optional `sight: KindSight` and `give_up_ticks: u64`; `server/src/sim.rs:626–633` (`Sim::step_mob`) unconditionally runs `perceive_targets` for every `Mob`; `server/src/sim.rs:809–810` (`Sim::register_mob`, used by `spawn_content_mobs`, desk `spawn_mob`, and save restoration) refuses any kind without `hunt` and `sight` (`SpawnMobError::NotAHunter`); and `core/src/content/server.rs:489–491` (`ServerContent::resolve_mob_spawns`) rejects `world.mobs` entries whose kind has `hunt.is_none()`.
- **Wrong side:** `server/src/{mobs,sim}.rs` and `core/src/content/server.rs:489–491` against `D-3POLEMZNRYHNLS6C`, `D-JVZKFAZKHJMQBQBJ`, and `core/src/content/actors/validate.rs:119–135`. Idle wander is a general mechanism that passive creatures in a second game select without `hunt`; coupling `Mob` and mob spawning to `hunt` makes valid `wander`-only kinds unspawnable (or, if non-hunting mobs were intentionally out of scope, `KindContent::validate` accepts an unspawnable kind at `ActorsContent` load against `PILLARS.md:24–26`).
- **Fix — backlog:** file a backlog item to decouple `Mob`, `Sim::register_mob`, `Sim::step_mob`, and `ServerContent::resolve_mob_spawns` from requiring `hunt`/`sight` (making hunt/sight optional on `Mob` so any non-player kind can spawn and wander), proved by a server module test spawning and stepping a `wander`-only kind.

### 2. Should — `CoreApi::enqueue` wraps `input_seq` at `u32::MAX` back to `1`, wedging `Pilot::receive` and `Predictor` instead of ending the session

- **Check:** 3 and 4.
- **Evidence:**
  - `.work/slice/U-Z6CGNDOIBQFD2UYB-predict-walk/DESIGN.md:53` states: *"End the session rather than reuse an exhausted sequence (`Pilot` orders numerically)."*
  - `server/src/pilot.rs:250` (`if input.seq <= self.newest_seq { return Received::Repeat; }`), `core/src/predict.rs:481,492,494,506` (`seq <= base.applied_seq`, `self.fence.max(seq)`), and `core/src/protocol.rs:985–986` (`BuildOutcome` spans) all compare `seq: u32` strictly numerically without modular wrap.
  - While `Pilot::relocate` and `Sim::place` (`server/src/pilot.rs:189–193`, `server/src/sim.rs:1132–1140`, added in `d0e41cac`) enforce `u32` generation exhaustion with `checked_add(1).ok_or(Exhausted)`, `CoreApi::enqueue` (`capi/src/state.rs:1353`) still computes `let seq = self.input_seq.wrapping_add(1).max(1);`. Wrapping `u32::MAX` back to `1` causes `Pilot::receive` to drop every subsequent input forever as `Received::Repeat` and `Predictor::record` to trip a non-monotonic sequence hole (`self.fence = u32::MAX`) that `applied_seq` never passes.
- **Wrong side:** the code (`capi/src/state.rs:1353`), against `.work/slice/U-Z6CGNDOIBQFD2UYB-predict-walk/DESIGN.md:53` and `Pilot`/`Predictor`'s non-wrapping sequence ordering.
- **Fix — backlog:** file a backlog item (or fold into open `slice/predict-walk` / `slice/predict-build` before close) replacing `wrapping_add(1).max(1)` in `CoreApi::enqueue` (`capi/src/state.rs:1353`) with `checked_add(1)` and ending the session cleanly on sequence exhaustion, with a unit test at `input_seq == u32::MAX`.

### 3. Should — Project merge accounting in `project/mork/STATE.md` still omits CI run IDs and `eb97d06c`, and `AGENTS.md` lags the two-server demo and mixed `agy`/`pi` delegation

- **Check:** 2 and 4.
- **Evidence:**
  - `AGENTS.md:79–85` (`cadence`) requires every code merge on `.work/project/U-BG2G5L2AFA3Y5FQD-mork/STATE.md` to log its CI run ID and every counted merge to use `"drive: <unit> merged, CI <run id>; merge n of 3 since the review at <commit>"` (*"so a line missing either reads as incomplete"*).
  - Across `d1cd4de2..9150e86b` in `.work/project/U-BG2G5L2AFA3Y5FQD-mork/STATE.md:485–489`:
    - `:485` (`61a73bab`) still reads `CI 49173442748 pending`;
    - `eb97d06c` (a direct code/workflow commit on `main` editing `.github/workflows/ci.yml` and `AGENTS.md` under `U-ZNOMEY6DKQTPHO2G`) has no project log entry or CI run ID;
    - `:486` (`d0e41cac`, `predict-walk` task 2) omits `CI <run id>` (its failed attempt 2 run `49177733069` is named only in `B-7CO75WAKE5XRBRJI:9`) and writes `since review 45` instead of `since the review at d1cd4de2`;
    - `:488` (`e85552ff`, Review 45 fixes — which modified `capi/src/ffi.rs` and `core/src/content/client.rs`, so it was a code merge, not `(records)`) omits `CI <run id>`;
    - `:489` (`78aaf23b`, `zombie` task 3) omits both `CI <run id>` and `since the review at d1cd4de2`.
  - In `AGENTS.md`:
    - `:75–78` (`demo`) still describes a single demo server on `0.0.0.0:7777` with `--content <MORK_OUT>/content/base`, whereas the owner's 2026-12-13 `impaired-play: second-server` ruling (`project/mork/STATE.md:482,487,490`, `slice/predict-walk/DESIGN.md:221–222`) runs a clean server on `:7777` beside an impaired `rtt-100` server (`--link-latency-ms 50 --link-loss-permille 20`) on `:7778`;
    - `:27–30` (`roles`) still says every coder and review runs *"through pi started in the branch's worktree"*, whereas the owner moved coding and review lanes onto mixed `agy` and `pi` delegation (`project/mork/STATE.md:470,486,489`).
- **Wrong side:** `.work/project/U-BG2G5L2AFA3Y5FQD-mork/STATE.md:485–489` and `AGENTS.md:27–30,75–78`.
- **Fix — record or doc fix:** backfill the completed CI run IDs, `eb97d06c`, and `since the review at d1cd4de2` wording in `.work/project/U-BG2G5L2AFA3Y5FQD-mork/STATE.md:485–489`, and update `AGENTS.md:27–30,75–78` for the `:7777` / `:7778` demo pair and mixed `agy`/`pi` role execution.

### 4. Should — `slice/zombie`'s `DESIGN.md`, `PLAN.md`, and `STATE.md` lag `78aaf23b` (`zombie` task 3) and `9150e86b`

- **Check:** 2 and 4.
- **Evidence:**
  - `PILLARS.md:51` and `AGENTS.md:17–18` require a branch to keep its `STATE.md`, `DESIGN.md`, and `PLAN.md` current in the same commits as the code they describe.
  - Commit `78aaf23b` (+1,481 lines) landed `WanderContent`, `WanderStream` / `WanderState`, and `movement::jump_clears_step` and updated `slice/zombie/STATE.md`'s `Scope` and `Evidence`, but left `.work/slice/U-45X757YODQ7ARBVM-zombie/DESIGN.md` and `PLAN.md` on the pre-task-3 design:
    - `DESIGN.md:47` still says *"Wander, when it comes, draws from its own seeded stream"*;
    - `DESIGN.md:136–156` (*"Which values are content"* and *"Errors at load"*) lists only `sight` and `hunt`, omitting structural `wander` selection, its tuning values (`pace_m_per_s`, `pause_min_s`, `pause_max_s`, `radius_m`), its player-kind prohibition, its braking-pause and `goal_radius_m` load errors (`core/src/content/actors/validate.rs:58–115`), and `MorkHabitus::validate_against_tick`'s gravity-vs-`jump_speed` check;
    - `DESIGN.md:163` still says *"With nothing to do, it stands still"* and omits chasing jump-climb (`movement::jump_clears_step`), post-chase home re-anchoring (`WanderState::reset_at`), and the interaction with `D-4DJW22T654YXHX4K` on `mork.bestiary:zombie_1` (`content/packs/mork.bestiary.ts:44,46`: `step_height: 0.6` auto-steps 1-voxel rises without jumping, while `jump_speed: 6.0` at `gravity: 24.0` has apex `~0.65 m < 1.0 m`, so 2-voxel walls stay unclimbable unless a kind has a higher jump or sub-voxel `step_height`);
    - `DESIGN.md:218` still lists *"wander and jumping when blocked (task 3)"* only under *"Narrowed out of the tracer"*;
    - `PLAN.md:180` leaves `- [ ] **3. Wander and climb.**` unchecked; `:188` says `**Measured run:** scenario-world as in task 1, with the hunter wandering`, contradicting `content/packs/mork.test.ts:94` and `STATE.md:78,115` (`mork.test:hunter` omits `wander`, and the noon `hunt` phase chases eight lit players); `:203` still says *"task 3 is in review on task/zombie"*; and `:210,213` omit `wander` and task 3's `20261214T001446Z` run;
    - `STATE.md:66` (`## Next`) still points playtesters at `d0e41cac` with a kept world (*"and the demo moves to a build with task 3"*), overtaken by `9150e86b` (`project/mork/STATE.md:490`: both demo servers now run `78aaf23b` on fresh worlds), and `:93` still drafts mechanism selection as `(`sight`, `hunt`)` apart from `:107`'s `wander` draft.
- **Wrong side:** `.work/slice/U-45X757YODQ7ARBVM-zombie/{DESIGN,PLAN,STATE}.md`.
- **Fix — record or doc fix:** update `.work/slice/U-45X757YODQ7ARBVM-zombie/{DESIGN,PLAN,STATE}.md` for `78aaf23b` and `9150e86b` (its worktree is at `78aaf23b`, matching `main`): document `wander`, `jump_clears_step`, and `zombie_1`'s 1-voxel walk / 2-voxel wall behaviour in `DESIGN.md`, check off task 3 and reconcile `:188,203,210,213` in `PLAN.md`, and refresh `STATE.md:66,93`.

### 5. Should — Open prediction/milestone docs and four records (`D-IBRU`, `D-XBNN`, `B-JJEY`, `B-DB44`) lag `61a73bab`, `d0e41cac`, and `78aaf23b`

- **Check:** 1, 2 and 4.
- **Evidence:**
  - **Open unit docs after `d0e41cac` (`predict-walk` task 2):**
    - `.work/slice/U-Z6CGNDOIBQFD2UYB-predict-walk/STATE.md:41,167`: `:41` (`## Next`) still says Task 2 *"is ready to merge on `task/predict-walk`"* and Task 3 *"begins after Task 2 merges"* (Task 2 merged at `d0e41cac` and Task 3 is active); `:167` (`## Harvest`) still says *"No code measured yet; verify frozen footprints... in PLAN tasks 1–3"* beside `:166`.
    - `.work/slice/U-MTZREF7D7WPMUOWO-predict-build/{STATE.md:24,27,DESIGN.md:289,PLAN.md:12}`: `STATE.md:24` and `PLAN.md:12` still say `predict-walk` task 2 *"is in flight"*, `STATE.md:27` says *"Next: wait for `predict-walk` task 2 to merge to main"*, and `DESIGN.md:289` still lists `prediction-latency` as an open risk/question (contradicting `DESIGN.md:235–236` and `STATE.md:30`).
    - `.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/{STATE.md:55,61–62,tracer-predict-walk.md:10}`: `STATE.md:55` keeps the superseded `persist` tracer paragraph (*"Slice closure ... remains with tasks 3–5"*) above `:61` (*"slice persist ... delivered and closed"*, against `PILLARS.md:48`); `:62` still describes `predict-walk` at `94509a84` with *"both impairment presets smoked; hardening ... remain[s]"*; and `tracer-predict-walk.md:10` still says task 3 runs both presets awaiting `prediction-latency`.
  - **Decisions and backlog records overtaken or widened in this range:**
    - `D-IBRULKICUTKAUGUH:7–9,18,24`: `d0e41cac` implemented `:24`'s sibling `test-hooks` / `test-inputs` switch `ignore_actors` (plus `actors_queued_tick`) in `core/src/shared.rs#ignore_actors`, `capi/src/state.rs#ignore_actors`, and `server/tests/scenarios/walk.rs#lose_each_stream_of_the_tick`, while `D-IBRULKICUTKAUGUH` still cites only `ignore_ticks` and `server/tests/night.rs`.
    - `D-XBNNKJR7UBBUIRZK:7`: `refs:` points at `capi/src/state.rs#send_input` (now the explicit-stamp protocol test entry point) rather than `capi/src/state.rs#enqueue` (`:1366`, where production `CoreApi::walk` starts the own strike).
    - `B-JJEYQYX6YGNPH5B3:8,11–12`: `61a73bab` (`predict-build` sub-step 1) added `ServerStats::builds_stalled` (`server/src/stats.rs:137`, `server/src/sim.rs:1154`) and per-seat `BuildOutcome::Dropped` / `BuildOutcome::Refused` wire spans (`server/src/pilot.rs:281–285,327–349`), leaving `input_room` sizing and a server-side `builds_refused` counter (`server/src/sim.rs:1402–1404` still increments only `inputs_refused`).
    - `B-DB445PHF25GQVI2G:13`: `78aaf23b` added a new consumer of the 5-bit wrapping `incarnation: u8` — `WanderStream::for_mob(..., id, incarnation)` (`server/src/mobs.rs:50–52`, `server/src/sim.rs:820`), which reuses the same PRNG seed after 32 spawns in a slot — not yet listed in `B-DB445PHF25GQVI2G`'s scope note.
- **Wrong side:** the cited unit docs and `.work/{decisions,backlog}/` records.
- **Fix — record or doc fix:** update `milestone/shared-world/{STATE.md:55,62,tracer-predict-walk.md:10}`, `D-IBRULKICUTKAUGUH`, `D-XBNNKJR7UBBUIRZK:7`, `B-JJEYQYX6YGNPH5B3`, and `B-DB445PHF25GQVI2G:13` on `main`, and refresh `slice/predict-walk/STATE.md:41,167` and `slice/predict-build/{STATE.md:24,27,DESIGN.md:289,PLAN.md:12}` in those active branches' next commits (`AGENTS.md:17–20`).

### 6. Should — No measuring-host `suite-measure` run was taken for Review 46 (`PILLARS.md:150–152`)

- **Check:** 4 and 5.
- **Evidence:**
  - `PILLARS.md:150–152` states: *"the whole suite is judged on a quiet measuring host, not on the build host, whose load would void it, at each overarching review and each milestone measure."*
  - The last counted run on the measuring host is Review 45's at `d1cd4de2` (**149 s of 151 s**, 1,068 Rust tests). Since `d1cd4de2`, `d0e41cac` dropped the `each-way-100` server from `scenarios::walk` (~15.6 s solo on the build host) while `61a73bab`, `d0e41cac`, `e85552ff`, and `78aaf23b` added **+39 Rust tests** (`1,068 → 1,107`). Only unmeasured build-host runs (`126 s` on `d0e41cac`, `109 s` on `e85552ff`, `127 s` on `78aaf23b`) exist in this range, which `PILLARS.md:139–140`, `D-RU5OXNOXJ2EKDEIZ`, and `D-P3OJF4OCK3VFPXCE` treat as data points rather than a budget judgement.
- **Wrong side:** review-cadence execution against `PILLARS.md:150–152` (no measured run at `9150e86b`).
- **Fix — record or doc fix:** take `mise run suite-measure 9150e86b` on the measuring host and save its report beside the milestone so the post-`each-way-100` baseline is on measured footing before `slice/predict-build` adds its scenario phases.

### 7. Nit — Small code and comment hygiene slips introduced in `d1cd4de2..9150e86b` against open hygiene items (`B-4QUE`, `B-M222`, `B-BCBM`)

- **Check:** 3 and 4.
- **Evidence:**
  - **Two `0.25` m discrete-tick arrival constants across crates:** `78aaf23b` added `pub const WANDER_ARRIVAL_M: f32 = 0.25` in `core/src/content/actors/kinds.rs:21` (*"below this distance a discrete-tick walker can overshoot and orbit its goal"*) beside `pub const LAST_SEEN_ARRIVAL_M: f32 = 0.25` in `server/src/mobs.rs:15` (`B-4QUEBIZ5LBNSHCJS:12`), both guarding discrete-tick `steer_towards` arrival (`server/src/mobs.rs:181,194` vs `server/src/sim.rs:656`).
  - **Four new bare `#[allow(clippy::cast_precision_loss)]` attributes without `reason = "..."`** in production `core/src/predict/evidence.rs:280,283,285,287` (`d0e41cac`, against `PILLARS.md:126`; `:278` uses a trailing comment rather than `reason = "..."`, while `78aaf23b` fixed the three `server/src/mobs.rs` bare allows listed in `B-4QUEBIZ5LBNSHCJS:18` and shifted `yaw_from_radians` to `server/src/mobs.rs:238–246`).
  - **New unit-`DESIGN` citation in production module doc:** `core/src/predict/evidence.rs:1` cites `(DESIGN, evidence that distinguishes correction from travel)`, which will dangle once `slice/predict-walk` finalizes and deletes `DESIGN.md` (`PILLARS.md:52–53`; `B-M2226Y2YATSJREK5`).
  - **Rename cross-reference in `PILLARS.md`:** `e85552ff` added `the_shipped_script_keeps_the_display_type_boundary` by name to `PILLARS.md:70`, while `B-BCBM5NPZW5TPH7GH:39` queues renaming that test and notes updating `D-KTYO7L723HV5Z7X7` on rename without mentioning `PILLARS.md:70`.
- **Wrong side:** `core/src/predict/evidence.rs:1,278,280,283,285,287`, the duplicated `0.25` m arrival constant, and `B-BCBM5NPZW5TPH7GH:39`.
- **Fix — record or doc fix:** update `B-4QUEBIZ5LBNSHCJS` (add `core/src/predict/evidence.rs:278,280,283,285,287` and `WANDER_ARRIVAL_M` unification/justification; drop the three resolved `server/src/mobs.rs` allow sites and update `yaw_from_radians` to `server/src/mobs.rs:238–246`), append `core/src/predict/evidence.rs:1` to `B-M2226Y2YATSJREK5`, and add `PILLARS.md:70` to `B-BCBM5NPZW5TPH7GH:39`.

## Check 5: the suite against the rule

- **Figures and `Check` budget:** On the build host (unmeasured), `d0e41cac` (`predict-walk` task 2) ran `126 s` of `151 s` (`check` `42 s` of `60 s`), `e85552ff` (Review 45 fixes) ran `109 s`, and `78aaf23b` (`zombie` task 3) ran `127 s` of `151 s` (`check` `37 s` of `60 s`) with **1,107 Rust tests** (`+39` over Review 45's `1,068`). On `main`'s CI at `d0e41cac`, `Check` breached its `60 s` budget once at `62 s` (covered by active `task/check-speed` `U-ZKIHKPRSIUMY22VY`, `b6f6502e`), and `world::clients_agree_on_every_chunk_after_edits_on_a_clean_link` failed once on an unread worker CPU sample (tracked as priority-1 `B-7CO75WAKE5XRBRJI`, `8ff26d9d`). The last counted measuring-host suite run remains Review 45's `149 s` of `151 s` at `d1cd4de2` (Finding 6; folding `servers.txt:102` remains tracked in priority-1 `B-4VDZZNUIRAN3L36H`).
- **`server/tests/servers.txt` changes (`96 → 96` entries; 0 added):**
  - `scenarios::walk::a_player_predicted_over_an_impaired_link_walks_to_the_wall_and_settles_where_the_server_says` (`:108`, renamed after dropping `each-way-100`, saving ~15.6 s solo on the build host): **holds** (one `rtt-100` server exercising 50 ms / 20 permille link conditioning on both sending endpoints, which clean-link scenarios cannot share).
  - Every new test in `61a73bab`, `d0e41cac`, `e85552ff`, and `78aaf23b` ran in module tests (`core`, `capi`, `server::pilot`, `server::mobs`, `server::sim`) or extended existing shared scenarios (`scenarios::walk`, `scenarios::keys`, `night`, `allocation`) with zero new server starts.
- **Wall-time assertions and unlisted servers:** `.config/wall-windows.txt` remains empty and `scripts/wall-check.sh` holds; no unlisted server or scripted-client starts were added.

## Raised importance

Raised from local to `structural` under `D-DIFJIZBEBYFBX2NZ` (the lead applies `importance: structural` directly; no existing `structural` or `cornerstone` rank needs lowering or moving):

- `D-RU5OXNOXJ2EKDEIZ` — *The reference machine builds nothing; the agents' build host builds and ships bundles to it.* Enforces `PILLARS.md:136–145` ("One reference machine") and `AGENTS.md:45,47` across `scripts/deploy.sh`, `scripts/bundle-run.sh`, `scripts/budget.sh`, and every measured unit.
- `D-P3OJF4OCK3VFPXCE` — *The suite's time is judged on a quiet measuring host, not the build host.* Enforces `PILLARS.md:140,150–152` ("The cycle stays lean") and `AGENTS.md:44,46,151–153` across `scripts/test.sh`, `scripts/suite-measure.sh`, and `mise.toml`.
- `D-P47MGYQK4IQPVQZO` — *A content value says it is invalid in one shape: `validate`, `validate_against`, or a free `validate_<noun>`.* Workspace-wide content-validation contract (17 `refs:` across `core/src/content/`, `core/src/actors/`, `core/src/world/`, and `server/src/server.rs`), leaned on by every content schema addition including `WanderContent` (`78aaf23b`).
- `D-36K4AQOLEWBYYNCE` — *The datagram ceiling is QUIC's floor for any path and connection id; every datagram count derives from it.* Governs `MAX_DATAGRAM_BYTES` and every per-datagram bound (`MAX_ACTORS`, `MAX_DIGESTS`, and `MAX_BUILD_OUTCOMES` in `61a73bab`), leaned on by `avatar`, `devtools`, `zombie`, `predict-walk`, and `predict-build`.
- `D-4DJW22T654YXHX4K` — *One block of rise is walked, not jumped; two blocks are a wall.* Governs `core/src/movement.rs` (`step` and `jump_clears_step`), `core/src/content/habitus.rs`, `content/packs/mork.{body,bestiary,test}.ts`, `capi/src/remotes.rs` (`D-BWD3ZZNLOFHRNKOO`), `core/src/predict/evidence.rs#Manoeuvres::LEDGE`, `slice/predict-walk`, and `slice/zombie` task 3.
- `D-FM5HROUS7T3JWQNK` — *The world seed is split: a client-visible terrain seed and a server-secret seed.* Spans `core/src/world/worldgen.rs`, `slice/persist` (`world.save`, `D-FSLDFU4UE2IYJJPF`), and `slice/zombie` task 3 (`server/src/mobs.rs#WanderStream::for_mob`).
- `D-WCYUPM2IJV7XZDQD` — *A build carries the client's quantised look as a direction.* Spans `core/src/build.rs#Look`, `core/src/protocol.rs`, `capi/src/state.rs#aim`, `client/src/dig.c`, `server/src/sim.rs`, `slice/predict-walk`, and `slice/predict-build`.
- `D-BRJGP6EVDI7UABQI` — *Chunks are 16 cubed, in a world 2048 voxels tall.* Sibling to structural `D-SFT73DWJCAWLJOYP`, `D-IBHNQ4KHH6FS5FEP`, and `D-NSOU4ADVCOQXUYOB`; sets `EDGE` and `MIN_Y..MAX_Y` across worldgen, meshing, sky heights, persistence, collision, and perception.

## For the owner

No new owner calls from this review.

*(Still open with the owner from earlier sheets: `drive-calls/2026-12-13-review45` on restating `milestone/shared-world` criterion 4 to match slice 5c's content fetch and installed-pack check; `2026-12-12-power-rule` on the reference machine's power profile and supply; enabling the daily scenarios timer; and play judgements on `avatar` feel, `devtools` panel/keys, `zombie` hunt/wander, and `predict-walk` on the clean `:7777` and impaired `rtt-100` `:7778` demo servers.)*
