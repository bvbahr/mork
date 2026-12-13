# Plan

Each task leaves a playable build and is one reviewed merge. Task 1 is the tracer: every layer from
the server's judgement to a drawn guess, thin, proven through a real server. Lesson of predict-walk
task 1: the bugs that mattered passed module tests and surfaced only in the real-server scenario, so
each task's scenario phase lands with its first reviewable commit after the module tests, not last.
A wait added to make a test pass is a bug report, not a fix.

## Steps

- [ ] **1. One build guessed, told and drawn — tracer.**
  Order: predict-walk task 2 is in flight (it adds `Sim::place` and changes `enqueue`), so the
  server and wire commits come first and the predictor and capi commits after it merges. Each
  sub-step is its own reviewed commit, with a STATE checkpoint (what landed, its checks, what is
  next) in that commit.
  1. *Server and wire* (now): per-seat outcome ring (`2 * R`), outcomes where `Sim::build` judges,
     where `Pilot::stall` drops (one span) and where the pilot refuses on receipt (one span a tick);
     `Builds` queued before `Actors` in `tell`; outcome codes explicit in `protocol.rs`;
     `BUILD_OUTCOME_REPEATS` with its compile-time ceiling; full-datagram and malformed-count pins;
     re-pin the wire digest; the outbox per-tick accounting test counts the new datagram. Pilot
     tests: the ring survives `Pilot::restart` and is cleared by `Pilot::reset`.
  2. *Predictor* (after predict-walk task 2): `Sent` carries the build; entry table (judgement and
     state, grouped by chunk, `world.predicted_builds`), entries leaving with their chunk; judge view
     with unready detection and the crowded rule (counted staleness, highest mode speed), both kept
     at the first judgement in replay; aim from `told_position` of the horizon.
  3. *Client*: `Event::BuildOutcome`, matching and missed rule replacing `hear_own_build`, strike from
     the first judgement, dropped clearing the replayed build, outcomes for pending entries;
     `MorkBuildCounts` through the C view. A refusal heard in an outcome is a new fence input to
     `rebase`; tests show that an outcome and a frame refusing the same seq fence once.
  4. *Thin drawn path*: one shown slot (`JobKind::Overlay`, overlay record, mesh sources), released
     after the landed mesh is drawn; `Replica::settled` false while it is in use. The derived `2 * C`
     and the pool comes with task 2's capacity.
  Scenario: the dig rounds (`server/tests/world.rs#dig`) build through `CoreApi::walk` with
  `Controls.build`, by a play-with-build helper on `ScriptedClient` (the explicit-stamp `build` claims
  no schedule, so nothing would be replayed). Clean link: every sent build is heard or counted
  missed, no heard outcome contradicts the server's stats, no entry or shown slot is left, and the
  views agree with the server after settle; the heard count is reported, not asserted whole
  (L-WSVEY3N6VL7LSZIF).
  Contested phase, no waits: the two players stand within reach of the voxel but outside each
  other's grown box (at least 0.8 m plus the highest speed times the staleness away from it, so
  neither guess goes unpredicted as crowded); pump both clients until each can claim a clock, then
  each `walk`s a place into the voxel before either pumps again. Asserted from the server's stats:
  one build applied and one denied `Taken`, whichever seat the rotating order puts first. Asserted on
  the clients: each one's judged-landed count rose by 1 (both predicted), no heard outcome
  contradicts the server, and both settle to the server's chunk.
  Drawn invariants, which hold under any timing, checked on every pump of every phase: no mesh job
  submitted for a chunk whose entries write the view takes its resident slot as a source; once a
  chunk has drawn from a shown slot, it never draws from its resident slot below V until that shown
  slot is released. At the end the shown-slot high water is at least 1 (a slot is asked for at send)
  and no shown slot is left. Meshes drawn ahead of
  their landed version are a reported count, not asserted.
  Module tests: one outcome of each kind against a landed judgement; each outcome arriving while its
  entry is still pending (denied or unstored: entry goes and replay consumes the build writing
  nothing; dropped: build bit cleared; refused: the fence applies); a two-build chain unwinding;
  missed at strictly cover + R + 1; a landed entry whose Edit was lost leaving when its chunk is let
  go; a crowded or unready replay keeping a judged entry's judgement; and with `Sim::place`: the
  outcome ring survives `Pilot::restart`, applied entries still resolve, pending ones clear. No new
  server start.
  Done when: the above pass in CI, the C client builds through it unchanged.
  Measured: `scenario-world` tick time and per-client bandwidth against the standing baseline on the
  reference machine (the `Builds` datagram is the only new traffic).

- [ ] **2. Drawn at once — playable.**
  Shown slots at capacity (`world.predicted_slots`, `MorkSessionSpec::predicted_slots` derived from
  it): fresh slot per rebuild while meshes pin the old, entries equal to the resident skipped,
  rebuild only on a changed voxel set, never a resident mesh of a chunk with entries, a per-mesh
  generation only if `due`/`listed` does not suffice. Debug text shows `MorkBuildCounts`.
  Done when: module tests cover rebuild on resident advance, release without flicker, rollback
  remesh, pinned old slots (one rebuild from the entries of the moment when the pin frees, waits
  counted; a landed guess drawn late when both slots are pinned; a chunk on a shown slot waiting
  on it with the pool empty; unpredicted only with no slot in the chunk and none free); the dig scenario's clean and lossy links end with every chunk drawn at the
  server's version and no shown slot; the allocation scenario
  `the_clients_pumps_allocate_nothing_while_its_chunks_are_meshed` is extended with predicted builds.
  Demo deployed; owner offered local play, and then the `predicted-sky` question.
  Measured: the drawn builder in `frame-eyes` (it already builds) with prediction on: frame time with
  overlay jobs charged and remesh counts, against its standing baseline.

- [ ] **3. Every outcome, loss and crowds — hardening.**
  Module tests take the full matrix (each outcome against each judgement, unjudged by each cause)
  and the capacity edges (table full, no shown slot, outcome ring overflow, stall dropping a whole
  lead's builds, a burst of refusals). The lossy dig scenario asserts the missed count and its
  rollbacks against DESIGN's rate. The impaired walk scenario
  (`scenarios::walk::a_player_predicted_over_each_impaired_link_walks_to_the_wall_and_settles_where_the_server_says`)
  gains a second client on the same impaired server and a building phase: both break and place,
  a pillar jump (jump and place under oneself, own box and chain), one contested voxel, and settle to
  the server's chunks with no entry or shown slot left (its servers.txt reason updated: still one
  server per preset). Also: placement reset with applied entries in flight, fence and fallback with
  entries, a gap under an entry, a remote and a mob near a placed voxel (crowded rule), a full frame,
  another player's edit into a predicted chunk. Footprint and wire ceiling rechecked in the records.
  Done when: those pass on Linux and Windows CI, worst-case overlay and remesh work is bounded and
  recorded, no unbounded path.
  Measured: both impairment presets, `MorkBuildCounts` per run.

- [ ] **4. Measure and play.**
  Once `prediction-latency` is answered, record its id; run DESIGN's measured acceptance on the
  reference machine from one commit, both presets, two players building; the answer's preset gates.
  `scenario-world` for tick and bandwidth; `frame-eyes`' builder, or predict-walk's `frame-walk`
  variant given the builder's script if it has landed, for frame time. Reject runs with no predicted
  build in the timed window. Owner plays the measured build under the answered preset through dert
  and judges the feel; findings resolved before close.
  Done when: the three success criteria have evidence in STATE.

## Children

None: four tasks on branches off this slice, in order.

## Verification

- Scenario tests cover acknowledge, deny and roll back: the dig scenario's clean, contested and
  drawn phases (task 1), drawn settle (task 2), full matrix and loss (task 3).
- Two players building under impairment stay in sync: the impaired walk scenario's building phase
  under both presets (task 3) and the measured runs (task 4).
- Owner judges the feel: task 4's play on the measured build, verdict in STATE.

Gates throughout: module tests first, then extend a shared scenario; any new server start justified
in `server/tests/servers.txt` and reviewed (none planned). `timeout 10m mise run test`, `dev-proc
check`, independent review per merge, Linux, Windows and windows-run CI, suite-time comparison. No
wall-time assertions.
