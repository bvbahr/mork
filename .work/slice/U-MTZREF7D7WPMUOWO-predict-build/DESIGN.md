# Design

## Problem

A player's break or place shows only once the server's edit comes back, a round trip after the
click, while the walk (predict-walk) already moves at once. The client must show its own build at
once, as the server will judge it, and undo it exactly when the server denies it, without the
replica (the server's word, D-X64KZJS6PXJEYSZI) ever holding a guess. Three things decide the shape
and are settled here: where a build is aimed and judged from, how a guessed edit enters the walk's
replay, and how one acknowledged or refused sequence unwinds the guesses that followed it.

Today no per-build outcome reaches the client: the Actors header names one applied and one refused
sequence (`core/src/protocol.rs#ActorsHeader`), and `capi/src/remotes.rs#hear_own_build` infers the
newest build's fate from the own actor's last build, which is ambiguous with two in flight.

## Approach

### 1. Aim and judge origin

The server judges a build from `told_position` of the player's state at the start of the tick it
applies (`server/src/sim.rs#Sim::step_player`, L-E6KBK27TNMYCECM4). The client predicts the same
judgement with the same code, `core/src/build.rs#judge`, from the same pose: the replay state at the
start of the step that consumes the build (`core/src/held.rs#applied_at` picks the tick for both),
passed through `told_position`. A prediction is never judged from a pose the server could not have.

Aim (`CoreApi::aim`) resolves a click once, to target and look, from the eye of `told_position` of
the shown horizon state: the pose before the step of the next stamped tick when stamps run one a
tick, the steady case. It replaces task 1's deviation (raw shown pose, predict-walk DESIGN). When the
stamp skips ticks, the aim's pose and the judging pose differ by the held-input steps between; the
build keeps its target and look (never re-aimed, as dig.c holds it) and the judge at the consuming
step decides, as the server will. While the walk shows the server's pose (fallback, fence, no rules)
the click is aimed from that pose but judged lead ticks later, and is sent unpredicted. A base past
the shown horizon is a replay of no steps at that base, not a fallback: the cursor stays live at
the base's tick (with any overdue inputs folding on the next step as the pilot does), so a pause
between inputs does not drop prediction. Both are
counted: denials of builds whose stamp followed the previous by more than one tick, and builds sent
while the server's pose was shown.

When the predicted and the server's pose differ (late input, an unseen edit), a reach or sight
denial is the walk's misprediction, not a cheat or a fault: the build rolls back like any denial,
the rebase corrects the pose, and the outcome is counted as mispredicted with its reason. The
server's rule does not move.

**Occupancy.** `judge` on the server sees the builder at its exact pre-step state, players earlier in
the tick's seat order at their post-step state, and mobs at their pre-step state (`run_tick` steps
players in a rotating order, then mobs). The client has its own box exactly (the replay) and every
other actor only at its last told pose, a few ticks stale (about 6 at `rtt-100`: a metre at walking
speed, against a box 0.8 m half-wide). So the client judges with every actor of the newest frame,
mobs included, and when the placed voxel lies inside another actor's box grown by its kind's
highest speed over any of its modes (a player flies at 10 m/s) times the staleness, the build is
sent unpredicted rather than guessed. Staleness is counted, not assumed: the consuming step's tick
minus the newest frame's tick. A full Actors frame (31
actors, L-LV4XWVD3MPHJB3NI), an incomplete mid-frame pump, or an unknown actor kind may omit a
bystander, so a place in any of those cases goes unpredicted (`Cause::FullFrame`).
Both are counted.

**Unready.** `judge` reads a voxel it cannot see as `NotHeld` (`build.rs#judge`), a denial the
server, which holds its own residency, would not make. The client's judge view reports whether it
read any `Unready` voxel (chunk not current, `Replica::collision`); if so the build is sent
unpredicted, never predicted denied.

**In replay.** Both rules are taken at the first judgement. An unjudged entry stays unjudged in
every replay. A judged entry that comes out crowded or unready in a later replay keeps its previous
judgement, so a remote passing by, or a chunk briefly behind, does not flip a drawn block; only the
judge's own rules (reach, sight, taken, floating and the rest) re-judge it. An unready read matters
in replay only for voxels the judge's aim ray reads and collision does not: where collision reads a
chunk that is not current, the replay already stops (`Why::Missing`).

### 2. Predicted edits in replay collision

The replica is never written. The predictor keeps a fixed table of build entries beside its replay
ring (`core/src/predict.rs`); `Sent` gains the build (`at`, look, kind or block) so replay can judge
it. Every sent build takes an entry and keeps it until resolved; an entry holds its judgement
(landed, denied with reason, or unjudged when sent unpredicted) and its state:

- **pending**: in the replay ring, not yet applied by the server. Judged afresh in every replay at
  its consuming step, so a chain that rests on an earlier build unwinds by itself when that one
  goes: the later place is judged against the world without it and comes out denied (floating,
  unplaceable) exactly as the server will judge it.
- **applied**: retired from the ring by `applied_seq`, outcome not yet heard. Keeps its last
  judgement and applies from the replay's base, since it is in the server's world at the base tick.
- **landed at V**: the server said it landed at chunk version V. `Builds::written` yields the entry
  once the replica's contiguous `heard_version` covers V (so later edits already heard are not
  masked by an older guess), and the entry leaves the table once the replica holds that chunk
  resident at version V or later.

An entry of any state also leaves when its chunk leaves the replica (let go as the player moves
away): nothing it guesses can be drawn or collided with there, and a landed entry whose Edit was lost
would otherwise wait for a version the client never fetches.

Only entries whose judgement is landed (or that the server says landed) write the view; a denied or
unjudged entry writes nothing. Entries at one voxel apply in sequence order. While the walk shows
the server's pose there is no replay: entries keep their last judgement and stay drawn.

Replay collision, the judge and aim read one view: `ReplicaTerrain` with the entries that apply at
the step laid over `Replica::block`/`collision`. An entry over a chunk that is not current gives
`Unready` as today, so a replay over a gap still gives up (`Why::Missing`). Aim reads the same
view, so a player aims at what is drawn.

Capacity: `world.predicted_builds` in client content, ceiling `MAX_PREDICTED_BUILDS = 64` in code
(replay collision asks the view many times a step, so the table stays small and is kept grouped by
chunk; a query looks only at the entries of its voxel's chunk). A build sent with the table full is
untracked: its strike plays on as before this slice; counted.

### 3. Outcomes, denial and rollback

**Wire.** The server sends each client the outcomes of its builds as the player's private state
(D-X64KZJS6PXJEYSZI): a new per-client datagram `Builds` (tag 24), `count u8` then entries
`{seq u32, outcome u8, value u32}`, 9 bytes each. Outcomes, each encoded explicitly in
`protocol.rs` (the wire's identity digest covers `protocol.rs`, not `build.rs`):

- landed: `value` is the chunk's version after the edit;
- denied, one code per `Denied` reason;
- unstored (the store refused the edit);
- dropped through: every build of seq `seq` through `value` that the pilot held is not built, as a
  stalled step drops them (`Pilot::stall` drops all due builds at once, so one entry covers them);
- refused through: every build of seq `seq` through `value` that the pilot held is not built, as
  the pilot refused it on receipt.

A span can name a seq that is not a build, or one already resolved (a dropped span can cover a seq
refused earlier); the client applies a span only to its unresolved entries. The premise of one
refused span a tick is that stamps rise, as `Schedule::claim` makes them: once one input is too far
ahead or finds no room, every later one that tick is too. A refusal that does not extend the tick's
span starts another entry. Explicit stamps (`mork_core_send_input`, the tests' `build_at`) can make
more spans than that; past the ring they are missed, which is safe.

An outcome is made on the tick the build is judged, dropped or refused, and rides that tick's
`Builds` datagram and the next `R - 1` ticks'. `R` is `BUILD_OUTCOME_REPEATS = 4`, a mechanism
constant in `protocol.rs` beside the datagram it shapes: both ends must agree on it, and nothing in a
game's content depends on it. An outcome is missed only if all R datagrams are lost: about 1.6e-7 at
2 % loss, 1.6e-3 at the lossy scenario's 20 %. An honest client makes at most two entries a tick (the
step gives one judged build or one dropped span; receipt gives one refused span), so the per-seat
ring holds `2 * R = 8` entries; at most 74 bytes a tick, and none on a tick with no outcome younger
than R. A compile-time check holds `2 * R` within `(MAX_DATAGRAM_BYTES - 2) / 9 = 127`. A client
that makes more loses its oldest entries, which it then treats as missed. The ring is the seat's and
survives `Pilot::restart` (cleared by `Pilot::reset`, below).

`tell` queues `Builds` before `Actors`, so a client that hears a frame covering a build has usually
heard its outcome. The Actors datagram and the input are unchanged. There is no version to bump: the
wire's identity is a digest of its source (D-4Y4EBIKXBMFBDA77), so
`every_message_is_pinned_so_that_a_change_to_the_wire_moves_its_digest` is re-pinned.

**Client events.** The net thread emits one `Event::BuildOutcome {seq, outcome, value}` per entry,
as digests are emitted one by one: at most 8 a tick against the pump's event budget
(`pump.events`). The API thread ignores outcomes for seqs it has no entry for, and repeats of one it
has applied.

**Matching** (`capi`, driven by `Event::BuildOutcome` via `Remotes::keep_own_action` and
`Remotes::cut_own_action`). The own strike follows the first judgement: it plays when the build is
judged landed or unjudged, and is cut at send when judged denied (amending D-XBNNKJR7UBBUIRZK's
consequence). Then each outcome:

- landed as judged landed, or unjudged: the entry becomes landed at V; the strike plays on.
- denied, unstored, dropped or refused where landed was judged: the entry goes; the strike is cut;
  the next rebase (every pump) replays without it and re-judges every pending build after it; the
  drawn chunk is rebuilt without it. Counted by outcome and reason.
- landed where denied was judged: the entry becomes landed at V (the server's word). Counted.
- denied, unstored, dropped or refused where denied was judged or unjudged: the entry goes.
- dropped also clears the build from the entry's `Sent` in the replay ring, as `Pilot::stall` folds
  that input with no build: replay must fold it the same way.

An outcome can arrive while its entry is still pending (before a frame covers its input). Then:
- denied or unstored: the entry goes; `Sent` keeps its build, since the server consumed the input as
  a build (one build a tick), and replay consumes it the same way but writes nothing.
- dropped: the build is cleared from `Sent`, as above.
- refused: the entry goes, and the walk's fence for a new refusal applies, as it does for
  `refused_seq` in a frame.

**Missed.** A build is covered once a frame says the server has dealt with it:
`applied_seq >= seq || refused_seq == seq`. Cover is taken at the newest frame tick heard in the
build's placement (the transport drops older frames, `core/src/net/client.rs#on_datagram`). A build with no outcome is missed when a frame of tick
strictly greater than its cover tick plus R is heard. Its entry goes and the replica shows what it
holds. If the build landed and its Edit datagram was lost too, the voxel shows the old block until
a digest finds the difference and the chunk is fetched again, several round trips; counted as
missed, and as rare as both losses together.

Correctness never rests on an outcome arriving: the replica is the truth and every entry leaves it;
outcomes make the hand-over exact and timely. A placement change (`reset_own`) clears pending entries
with the ring, as the walk does; applied and landed ones stay until resolved or their chunk leaves.
A new session clears all. On the server the outcome ring is the seat's: it survives
`Pilot::restart` (the same player, its seqs going on) and is cleared by `Pilot::reset` (a new
player, whose seqs start again at 1).

### Drawn terrain

A chunk with entries that write the view is drawn from a **shown slot**: a chunk slot holding the
resident chunk with those voxels written in, built by a worker job (`JobKind::Overlay`, the edit
job's copy with a list of voxels and no expected hash). The list lives in a separate region of
overlay records, one per shown slot, each with a list at a compile-time cap
(`MAX_PREDICTED_BUILDS`); the chunk slots' headers (`core/src/session.rs#Job`) do not widen.

- An entry whose voxel already equals the resident block is skipped; a slot is rebuilt only when
  its written voxel set changes (an entry comes or goes, or the resident chunk advances under it).
  When a chunk still has writing entries whose net deduplicated overrides happen to match the
  current resident blocks (`filtered_len == 0`, e.g. a `Place` followed by a `Break` before the
  first `Edit` arrives), it still keeps a 0-override `ShownState` so neither the chunk nor its
  neighbours mesh from `resident` while entries write the view.
- `Tables::shown_states` is allocated only while a chunk has writing entries, bounded by
  `MAX_PREDICTED_BUILDS` (64) rather than `predicted_slots`. When a chunk's writing entries clear,
  `clear_overlay` frees `ShownState` and retires its shown slots immediately, tracking release on
  `Entry::{releasing, release_version, shown_slots}` (`Replica::releasing_entries`); chunks waiting
  on `free_shown_slots` queue in a dedicated `Tables::retry_shown` worklist so they never block
  `retry_entries`.
- A chunk with such entries is never meshed from its resident slot: its mesh and its neighbours'
  read the shown slot (`MeshJob::sources`).
- Task 1 landed one shown slot per chunk (`fdf6036e`); task 2 adds the second slot per chunk. A
  rebuild takes a fresh shown slot, since meshes in flight pin the old one (`Replica` keeps a
  source untouched until its job completes), and neighbour meshes pin shown slots too; the old slot
  is freed when its last mesh completes. A chunk holds at most two shown slots (`Entry::shown_slots
  <= 2`): the one drawn and one being built or still pinned. A further rebuild waits until the
  pinned one is freed, so the pins in flight never need a slot of their own, however deep the
  worker queue.
  - When the pinned slot is freed, the next slot is built from the chunk's entries as they are
    then: one rebuild for however many changes came meanwhile. Waits and their lengths are counted.
  - A new build in a chunk whose slots are released but both still pinned keeps its judgement
    (landed) and is drawn late, once a slot is free. A chunk already drawing from a shown slot
    waits on it, never falls back to its resident one. Only a build in a chunk with no
    shown slot, when the pool has none free, is sent unpredicted.

  Sizing: C is the chunks a reach sphere can touch, derived when the session is set up from the
  content's reach (habitus) and `CHUNK_EDGE_METRES` (8 m: 16 voxels at 2 a metre), as
  `(ceil((2 * reach + voxel) / edge) + 1)^3`, the box bound (8 for `reach <= 3.75 m`, 27 for
  `3.75 < reach <= 7.75 m`, 64 for a 10 m reach, whose sphere touches 10 to 12 chunks); the
  footprint check reports `2 * C` beside the declared `predicted_slots`. Fewer slots than `2 * C`
  is allowed: it only sends more builds unpredicted (counted), never a wrong one.
- A change remeshes the chunk and its 26 neighbours (`Replica::touch_meshes`, leaving resident-only
  actor lights and beam cones untouched). Existing `due`/`listed` marking (with single-in-flight
  `drawing.job` and `complete_mesh`'s all-sources `mesh_shown_sources` discard across `job.sources`)
  already replaces every mesh of a superseded slot, so no per-mesh shown generation is needed.
- Shown slots retire at once in `clear_overlay` once a chunk has no entries that write the view,
  while `Entry::releasing` holds the drawn mesh until a resident mesh at or after `release_version`
  replaces it, so an acknowledged build never flickers back.

Capacity: `world.predicted_slots` in client content, from which the client derives
`MorkSessionSpec::predicted_slots` (one source), in the footprint (D-PSG42SGCEEZ762OS). A build is
sent unpredicted for want of a slot only as above (no shown slot in its chunk, none free); counted.

**Light.** Block light floods inside the mesh job, so a placed light shows at once. Sky light starts
from the authority's column tops (D-DN5S2O3ILYK6OQWP: the authority is their one writer), so until
the edit lands a predicted roof leaves the column below it sky-lit, and a predicted break opens the
column down to the next solid block lit by flood (14) rather than by the sky (15). The never-darker
check (`core/src/replica/check.rs`) judges only settled frames; a frame drawn from a shown slot is not
the replica's state, so `Replica::settled` is false while any shown slot is in use, any chunk is
releasing (`releasing_entries`), or any drawn mesh was built from a shown slot
(`Replica::shown_meshes`). Collision, beams and actor
light read the resident slot.

### Counts

`MorkBuildCounts`, a sibling of `MorkPredictionCounts` in the C view: sent, judged landed, judged
denied by reason, unjudged by cause (fallback, unready, crowded, full frame, no slot, table full),
outcomes by kind and reason, mispredictions by reason, denials after a stamp gap, rollbacks,
missed, entry and shown-slot high water, shown-slot waits (`shown_slot_waits`,
`shown_slot_wait_ns_total`, `shown_slot_wait_ns_max`), completed overlay jobs (`overlay_jobs`),
and shown-sourced remeshes (`shown_remeshes`). `MorkBuildRollup` (`MorkPrediction::builds_rollup`)
summarises those counters for the debug overlay and run reports, formatted behind the C API by
`mork_core_walk_report` and `mork_core_builds_report` (`capi/src/walk_report.rs`).

### Bounds

Every predicted-build path is bounded per pump and per tick with zero steady-state heap allocations:

- **Overlay work**: `Predictor::sync_overlays` (`core/src/predict.rs`) visits only chunks with writing entries in `Builds` (bounded by `world.predicted_builds <= MAX_PREDICTED_BUILDS`). `Replica::set_overlay` (`core/src/replica/shown.rs`) allocates `ShownState`s from `Tables::shown_states` (bounded by `MAX_PREDICTED_BUILDS`, independent of `world.predicted_slots`: excess writing chunks keep an active `ShownState` queued in `Tables::retry_shown`). Shown-slot acquisition and `JobKind::Overlay` submissions in `Replica::try_start_overlay` are bounded per chunk by `Entry::shown_slots` (at most two slots, serialized by `BuildingPhase::InFlight`) and overall by `world.predicted_slots` and `Pool`'s `MAX_QUEUED_TASKS`. `Replica::try_again` drains `Tables::retry_shown` bounded by `MorkPumpLimits::retries` and `Tables::free_shown_slots`. Each `JobKind::Overlay` copies one chunk (`CHUNK_VOXELS`) and applies at most `MAX_PREDICTED_BUILDS` voxel overrides.
  - *Per tick (steady state)*: at most one build sent per tick (`Schedule::claim` / `Pilot`), so at most one overlay job on send and none on a matching `Landed` outcome (or one on rollback or when another player's edit advances resident).
  - *Per pump (worst-case burst)*: overlay submissions are capped by `min(MAX_PREDICTED_BUILDS, world.predicted_slots)` and `Pool`'s `MAX_QUEUED_TASKS`, and completions by `MorkPumpLimits::completions`.
- **Remesh work**: `complete_overlay` and `clear_overlay` call `Replica::touch_meshes` (`core/src/replica.rs`), marking only the chunk and its 26 neighbours as `drawing.due` and deduplicating in `Tables::to_mesh` via `drawing.listed` (leaving resident-only actor lights and beam cones untouched).
  - *Per tick (steady state)*: at most one chunk neighbourhood marked due on guess and one on release or rollback, coalesced by `drawing.due` / `drawing.listed` across overlapping changes.
  - *Per pump (worst-case burst)*: `touch_meshes` can mark at most one neighbourhood per active `ShownState` (bounded by `MAX_PREDICTED_BUILDS` across the held volume, deduplicated by `drawing.listed`), while actual worker submissions per pump are capped by `MorkPumpLimits::mesh_checks`, `Tables::free_meshes`, and `Pool`'s `MAX_QUEUED_TASKS`.
- **Footprint**: `Builds` and `MorkBuildCounts` (including `overlay_jobs` and `shown_remeshes`) live inline in `Predictor` (`core/src/predict.rs`); `Tables::shown_states` is sized to `MAX_PREDICTED_BUILDS`; `world.predicted_slots` in `content/local/client.ts` matches `derived_predicted_slots` (`core/src/session.rs`, pinned by `the_footprint_counts_predicted_slots_and_overlay_records_and_reports_derived_2c`) with 1-to-1 `OverlayRecord`s in the session block and `SlotHeader` unchanged.
- **Wire ceiling**: `BUILD_OUTCOME_REPEATS` and `BUILD_OUTCOME_RING <= MAX_BUILD_OUTCOMES` (`core/src/protocol.rs`, compile-time asserted) bound the `Builds` datagram per tick when active and emit nothing when idle; `MIN_OUTBOX` (`core/src/content/server.rs`, pinned by `server/src/sim.rs#a_tick_with_every_datagram_and_a_height_changing_edit_drops_nothing_at_min_outbox`) covers every datagram kind a tick can emit.

### Measured acceptance

predict-walk's `rtt-100` preset (50 ms and 2 % loss each way) gates and is played, the owner's
`prediction-latency` answer. Each run records `MorkBuildCounts`, `Builds` bytes per tick, tick time, and frame time with
overlay jobs charged. No wall-time assertions.

## Alternatives considered

Aim and judge origin:
- Raw shown pose, unquantised (task 1): the server never judges from it; reach edges mispredict.
- Re-aim at send time from the stamp's pose: changes what the player clicked across a skipped turn.
- Server judges from a pose the client claims, or with slack on reach: a second rule beside
  D-6YBFH3WEBI7SLHEA and a cheat surface; the client could no longer predict with the deciding code.
- Occupancy judged against stale remote poses as they are: mispredicts in every crowd; guessing
  nothing near another actor costs only the guess.

Predicted edits in replay:
- Write predictions into the replica and undo them: the replica stops being the server's word, and
  undo needs a log of overwritten voxels interleaved with arriving edits.
- One overlay with no per-step order (every guess applies from the base): a place resting on a later
  break would be judged against a world it was not built in; chains would not unwind.
- A table as long as the replay ring (512): replay collision would scan it at every voxel query.

Outcomes on the wire:
- Infer from the own actor's last build (today): ambiguous with several builds in flight.
- A register in the Actors header: no byte left at 31 actors; dropping to 30 actors is a decision of
  its own (L-LV4XWVD3MPHJB3NI) for something a separate datagram carries.
- On the control stream: head-of-line behind chunk answers, the slowest path the client has.
- A reliable stream of outcomes: more transport, and a lost packet waits a retransmit timeout.
- Repeat until the client acknowledges in its input: exact, but a second wire change (the input), and
  a client that stops sending inputs is repeated to forever; a fixed repeat count is bounded.
- R in server content, carried in `Welcome`: a second wire change for a value no game tunes.
- One entry per dropped or refused build: a stall drops up to the whole lead's builds at once, past
  any ring a fixed R allows.
- Retire a guess when the replica's chunk changes: cannot tell a denial from a lost edit.
- Keep a missed entry until its chunk's version moves: a denied build's chunk may never move, so the
  guess would stay drawn forever.

Drawn terrain:
- Overrides patched into the mesh job's volume from a table the API thread changes: a worker would
  read while the table moves, or every mesh header would carry the whole list.
- The voxel list in every chunk slot's header: widens thousands of headers for a handful of slots.
- Drawing the guess as separate geometry over the chunk mesh: cannot hide a broken block.
- Predicted column tops for sky light: a second writer of tops, against D-DN5S2O3ILYK6OQWP; the owner
  ruled `keep-server-tops` on sheet `2026-12-14-predict-build` (STATE).

## Risks & open questions

- Shown slots remesh 27 chunks per change, twice per build (guess, then landing); the builder's
  frame cost is measured in task 2, before the slice is played.
- Crowded and full-frame builds go unpredicted; the counts say whether that is felt in play.
- Frames can overtake `Builds` datagrams on a reordering link, declaring a heard-late outcome missed:
  it takes about 2 ticks of reordering (the frame of cover + R + 1 ahead of the last repeat), is
  harmless (the late outcome finds no entry), and is counted.
- Shown-slot release and the mesh of a superseded slot are the subtle part of drawing; task 1 proves
  one slot through the real server before anything is played.
