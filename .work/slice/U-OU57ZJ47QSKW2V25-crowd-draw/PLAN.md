# Plan

Each step is one commit with its tests, taken in order. The milestone's DESIGN.md holds the why, and its PLAN.md
slice 2 the source of these steps. Each step is measured before the next. Mesh and composer LOD are built either
way, as the milestone's criterion 1 names them; cheaper vertices only while D256 still fails a limit.

Every measured claim is a bare `mise run deploy U-OU57ZJ47QSKW2V25 <run>` on the reference machine, sharing its
serial queue with slice/told, and its figures go in Evidence. D128 and D256 are the milestone's zombie-only workloads
(owner, call 2): 126 and 254 zombie_1, a crowd doll of the player's kind and the bench's own doll.

**Start now:** step 7's owed evidence. Step 7 (the announced capacity, ruled and built: DESIGN.md) is built and gated; what it still owes is a windowed run on a display host, the footprint lines and a base-set client drawing all 48 on a demo-horde server (step 7's Footprint and On the demo). Step 6 (the moved gate) is conditional on told's D128 result (step 6b, in progress), independent of that evidence. Step 5 is not needed while D256 holds; steps 1, 2a, 2b, 3a, 3b and 4 are done and measured (2b's look in motion the owner judged fine; 3b's is the owner's). Calls 1 to 3 are answered (sheet
`drive-calls/2026-12-15-horde-and-backlog.ask.json`), so D128 and D256 are judged as they are measured.

## Steps

**1. The mix, measured.**
- [x] 1a. **A count per kind.** The crowd's content (`world.actors`) gains a count per kind, stood by
  `capi/src/crowd.rs#Crowd` in a deterministic placement; the single-kind and uniform-mix forms stay, so the bogling
  bench is unchanged. Evidence: crowd module tests that each kind's standing count matches its content and that
  standing allocates nothing; the renderer-reported drawn count per kind in the measured runs; the bogling bench's
  draws unchanged.
- [x] 1b. **Night, with carried lights.** The crowd run gains a night visit with a glowstick and a flashlight
  carried in view through the existing frame path's carried lights, and reports each kind's drawn count. Evidence:
  `crowd-d128`, `crowd-d128-night`, `crowd-d256` and `crowd-d256-night`, with `trial-actors` beside them; the
  baseline of every later step.

**2. Mesh LOD.**
- [x] 2a. **Derivation.** This slice's DESIGN.md settles how LOD meshes are derived from the pinned meshes
  (B-H4A3HQP4RZLBSDJG: 2 to 4 times fewer triangles) and the distances, in content. The derivation is deterministic
  and its meshes live in the content block (DESIGN.md, Mesh LOD). Evidence:
  - the tests DESIGN.md's Algorithm names: the search over counts that are not monotonic, tiny and emptied parts kept
    by the fallback, zero-area source triangles and a zero-extent part, mixed-bone faces, differently coloured corners
    mapped to one representative (each surviving corner keeps its own colour, never shared across colours),
    zero-area survivors, nonfinite input refused, and a pinned mesh derived twice with identical vertex and index
    values;
  - measured equal to filled block size;
  - the actual block bytes at freeze, the increment and the total.
- [x] 2b. **Drawing by distance.** The instanced draw picks each actor's LOD by its distance, one draw per occupied
  kind and level. Evidence:
  - a draw test of the level chosen at each distance band;
  - the four crowd-d runs (D128 and D256, day and night), each reporting vertices, triangles, occupied draws, actors
    and upload p99 separately, against DESIGN.md's hypothesis.

  The owner judged the look in motion, moving through and hovering about both thresholds with animated mobs and
  dolls: "looks fine" (sheet 2026-12-16-lead-trial, lod-look), so no hysteresis is needed.

**3. Composer LOD and the pump.**
- [x] 3a. **Cycle cuts** (B-YQYKVBXID4UQALRM). Profile posing in `core/src/actors/` and palette assembly, and cut
  cycles per actor without changing a pose. Evidence: the composer's fixtures still match; `crowd-d256` with
  actors-pump's cycles per actor before and after. Measured: cycles per actor from `actors_pump::counted` on the
  bogling bench (-11.8 %); `crowd-d256` itself gives actors-pump thread CPU timings, not cycles.
- [x] 3b. **Far actors posed less often.** Beyond a content distance, actors are posed every k frames, staggered by
  a stable phase assigned on entering the far population, after an immediate first pose; balanced phase occupancy
  gives an even steady-state share, not a per-frame bound (the first pump poses everybody, and selective departures
  can empty a phase); near actors are posed every frame. Evidence: module tests of the stagger
  (every far actor posed once in every k pumps after the immediate entry pose, while continuously far, an even share while the phases are balanced, the first-pump and
  departure exceptions, the same schedule on the same build) and of the
  fixtures for every posed frame; `crowd-d256`.

**4. The pump's spikes** (B-Y2USTBOURUFGQ3NX), done: bounded on the measured daytime workload, cause unresolved, no fix (STATE's Evidence). The night run and the comparison stay owed to the frame criterion (Verification). Explain or bound the actors-pump spikes at 256 on the code of step 3,
from the existing counters, ruling the open causes in or out. Evidence: `crowd-d256` and `world`'s
`actors_pump::bench`, with the finding recorded; a fix, if one follows, is its own commit with the reruns.

**5. Cheaper vertices, only if D256 still fails.** Packed vertices, yaw in the bone matrices or two texels a bone
(B-H4A3HQP4RZLBSDJG's candidates), each measured alone. Evidence: `crowd-d256` per candidate.

**6. The moved gate, if slice 1 moved it here.** Once both slices have landed, rerun slice 1's D128 server-told frame
on the merged code. Evidence: that run, or the gate recorded as moved on to slice 8 when slice 1 has not landed. It
waits on told's D128 result (step 6b), not on R128, and leaves step 7's windowed footprint and 48-zombie evidence
to be taken on their own. Not triggered: told's D128 frame passed (f5190562), so no gate moved here (review 65,
finding 5).

**7. The announced capacity.** The drawn-actor table holds the client's own crowd and the actors the server
announces slots for, up to the client's declared most; past that most, what the owner rules (DESIGN.md, Announced
capacity), ruled by the owner on 2026-12-17 (drive-calls/2026-12-17-drawn-capacity): refuse. About 1a's size, a
little more: smaller than 2a, 2b or 3b, as the session block already takes the announcement.
- **The spec splits the populations.** `MorkSessionSpec::actors` is the crowd alone, and a new `remote_actors` is
  the most of the server's actors the client draws, 0 for a client that draws none (headless, no kinds). A C API
  change and a protocol change (the decline reason below); no save change.
- **The core sizes the table at join.** `capi/src/actors.rs#Actors::session_layout` and `begin_session` lay the
  `Table` at the crowd plus `min(announcement.actors, spec.remote_actors)`, their sum checked (no overflow) and
  refused past `MAX_DRAWN_ACTORS` as today; a table is laid when either population is drawn. `Crowd::new` takes the
  crowd's count, not the table's; `Remotes` spawns at most its allowance, so neither population takes the other's
  rows.
- **Past the most: refused (the owner's ruling).** At the content stage (`client/src/visit.c`, where the announcement
  is judged), a client that draws the server's actors (`remote_actors` > 0) declines a server announcing more slots
  than `remote_actors`, before the session, with a reason the player reads (its text in content) and a new decline
  reason on the wire, `Decline::TooManyActors` (a protocol change: the digest moves). A client that draws none
  (headless, no assets: allowance 0) is never declined for it. The decline writes its own detail, the announced slots
  and the client's most, not the last failed content load's (`capi/src/state.rs#decline_join_for_actors`, C's
  `mork_core_decline_join_for_actors`), so both peers log what differed (`core/src/protocol.rs`'s decline contract).
  The refusal is for third-party or misconfigured servers: every set this repo ships announces at most the base
  client's most, which `core/tests/shipped_sets.rs` holds.
- **The window gates follow either population.** `client/src/window_main.c#update_actors` and `#stays_for_path`
  test one predicate, a table drawn for the crowd or the players (`session.actors` or `session.remote_actors`
  non-zero after init's no-assets cut), not `session.actors > 0`: a base window client (crowd 0) still pumps, draws
  and keeps its session for remote-only viewpoint shots. `init` sets the spec's crowd and `remote_actors` from what it
  kept (0 for both with no assets; the headless client sets both 0), not `app.actors.capacity`; `actors_scene_init`
  keeps the crowd alone, and the crowd and allowance sum is checked once `--actors` has replaced the crowd
  (`client/src/launch.c#settings_load`).
- **The renderer follows the table.** It is made at the session's start (`actors_scene.c#start`, as now) from the
  table's slots, which `MorkActorsView` gains as `capacity`, not from `ActorsScene::capacity`: the palette image's
  height, the placements, the lights and their CPU staging together. A table taller than the GPU's largest image
  fails the actors' start with the reason.
- **Content.** Client `world.remote_actors` is the most the client draws, the player's own actor among them; base's
  is 256 (the milestone's target, the owner's bound); demo-horde no longer overrides it.
- **Docs that change with it.** `capi/src/actors.rs#stand_crowd` and `#stand_crowd_counts` (the crowd's room is its
  own count, not the table's), `capi/src/crowd.rs#Crowd::new`, `capi/src/settings.rs` (`MorkSettings::remote_actors` is gone: the spec carries it).
- **Static allocation holds.** The table is laid in the session block at join, after the announcement and before the
  block freezes (`client/src/visit.c#open_session`), from two declared bounds, never resized.
- **Footprint at freeze.** The client prints the table's slots and bytes beside `memory session frozen`. Evidence: the
  table's bytes and the session block's for a base-set client on a base server and on a demo-horde server, and the
  increment between them.
- **Tests.**
  - capi, the split: zero crowd with remotes; a crowd with no remote allowance; both disabled (no table, no
    renderer); a mixed table where the crowd plus one is refused with remote rows free, and remotes never take the
    crowd's rows; the announcement under the most (the table follows it) and past it; each footprint measured equal
    to its fill; the sum's bounds and its overflow.
  - Past the most: the join declined with its reason and no session block taken, the reason both peers log naming
    the announced slots and the client's most, and a headless client and a no-assets client (allowance 0) joining the
    same server.
  - Every shipped set announces at most the base client's most (`core/tests/shipped_sets.rs`).
  - `client/src/admission.c`, tested in `admission_test.c`: the content stage's decision (above, at and below the
    most, zero, content held or not, the refusal first) and the table limit `launch.c` checks `--actors` against.
  - `server/tests/horde.rs`: its assertion that the set's client draws the server's capacity goes; one of its two
    players loads the kinds with the base set's `remote_actors` and draws all 48 zombies (the actors view's rows of
    the zombie kind). The `c_api.rs` footprint tests move to the split spec.
- **On the demo.** A base-set window client joining a demo-horde server draws all 48: its report's
  `actors: kind <k> drawn 48`, required, and the owner's eyes.

Per-actor culling is built only if the frame scenario or play shows actors off screen costing the share.

## Verification
Frame: step 1b's runs and the last step's `crowd-d256` and `crowd-d256-night`, counts checked as drawn. Pump: step 4.
Comparison: `trial-actors` beside each judged run, unchanged. Moved gate: step 6.
