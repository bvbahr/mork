# slice/avatar — design

Designer pass, 2026-12-08, amended after its Fable review, then folded with the owner's avatar calls and the second
overarching review (review-overarching-2026-12-08b.md beside shared-world: part 2 items 8 and 9, its unit-docs bullets,
part 4 C5-C9), checked against main at 5249b9d. Read: the slice STATE, the milestone PLAN, the named decisions,
`core/src/actors/*`, `core/src/content/{actors,habitus,assets}.rs`, `capi/src/{actors,remotes}.rs`,
`client/src/{crowd,camera,window_main}.c`, `core/src/{protocol,movement}.rs`, `content/packs/*`,
`tools/assets/src/content.rs`, skelly-assets at v0.16.0 (the pin), skelly's `presentation/src/render/{playerFigure,
ownBodyClip}.ts` and `engine/src/core/playerLookPose.ts` (deadvox's first-person body). Code is cued by path and symbol.

## Settled and open

Settled by the owner (avatar sheet, 2026-12-08): the doll, read and assembled in the core (D-L5Z3CAXLHO5IQNRE, its Why
amended); the eye height is the doll's, 1.708 m; clips requested from skelly-assets (issues 497 jump/fall/land, 498
place and dig, 499 the eye exported with the rig) and built meanwhile with the interims of section 1; pitch and action on
the wire, under the datagram ceiling from the transport (task 0); `walk_speed` stays 5 m/s, the run paced by distance
(a speed that varies at run time is B-ONQ5L45WEYABRBDH); the bare doll now, dressing a later slice; content's per-kind
movement, size, eye and reach is the kind's habitus (D-X2RP3UPR2HQ62XAI). Settled by the owner (overarching-2 sheet,
2026-12-08): the player's box stays 1.8 m and the doll's head clipping a ceiling on a jump is accepted (section 4); the
slice closes on the interim jump and place motions of section 1 (criterion 2); measured runs wait for other load to
fall under the limit before they start, then judge as now.

Settled, avatar-inline sheet (2026-12-08): typed per-kind clip content and the scoped D-BRIC amendment after
sol-6 review. The closer shot is delivered; the assembly judgement is on the standing-close sheet (answered: changes,
proportions against the terrain; doll-mesh follows it up).

## 0. What the player doll is, and what that means for the core

**The doll is not a mob.** `skelly.body` ships two things:

- `actors/player.1.{body,clips,glb}`: an 18-bone mobgen humanoid, "Player animation clips". Its GLB is a mobgen mesh,
  not the doll; the composer could load it, but drawing it fails criterion 1.
- **The player doll** (manifest `dolls[id=player]`): five voxel part models (`player_bust`, `_arm`, `_leg`,
  `_clavicle`, `_thumb`, ≈15k triangles assembled) seated on a 50-bone rig, `motions/doll.rig.json` (revision 15:
  fingers, clavicles, joint limits), each bone's `bind` naming model, part node, site, mirror and rest. Its clips are
  `motions` files on that rig: `doll.locomotion.json`, `doll.melee.json` (also `doll.guns.json`).

So the core gains, as D-L5Z3CAXLHO5IQNRE (amended 2026-12-08) says, a reader for the rig, a **doll assembler** (part
GLBs, thing-format node chains, seated by `bind`, mirrored copies with reversed winding, colour from material) and a
doll figure beside the mob `Humanoid` (`core/src/actors/rig.rs`), with a cross-check of its own (section 3). The doll
fits `MAX_BONES` (`core/src/actors/rigs.rs`, 50 of 64); its frames are pre-grounded (root height baked, barefoot), so
no ground fit runs. Doll clip frames have the mob pose clips' shape (root plus quaternions by bone), so sampling
(`pose::sample_clip`) is shared. The owner declined an assembled-doll export: dressing seats worn pieces on the same
bones by the same `bind` data (`bind.wears.rest`), so one assembler serves the bare doll and the dressed one.

**The kind's model.** On main a kind's entry holds its model as `<asset pack>/<name>` (`KindModel`,
`core/src/content/actors.rs`) beside its habitus (`MorkHabitus`, `core/src/content/habitus.rs`), and both are tuning:
`ActorsContent::feed_structural` hashes only the kind keys, so a model is covered by the full digest and not by the
structural identity (D-X2RP3UPR2HQ62XAI). The doll is named the same way: the player kind's model becomes
`'skelly.body/player'`. No tagged form: whether a name is a mob or a doll is the pinned manifest's to say, in its
`models` entries of kind `mob` and its `dolls` entries, and restating it in content would be a second copy.

A name found as a mob loads a `Humanoid`, one found as a doll loads a doll; a name in neither, in both, or in an asset pack
the assets do not list is an error. The integrated loader uses `Manifest::resolve` and `Manifest::kind_files`
(`core/src/actors/manifest.rs`); fetch uses the same resolution. `tools/assets/src/unpack.rs` places the pinned,
trimmed manifest beside the asset packs. `AssetsContent` is shared by the tools and runtime, without a second model list.
This replaces the former layout-derived paths and duplicated assets type (B-PNP4AKH5PAA6JZVW, completed).
The pin and shared assets content include `skelly.body`.

**Presentation content.** What only drawing reads goes in a client-local content file, `dolls.json`, keyed by kind,
`Local` scope (`core/src/content/mod.rs#Local`), so tuning it never moves the handshake: the gaits and their order, the
pitch shares, cross-fade times, the action's bone subtree, the first-person hides and the role-to-clip map.
A kind drawn as a doll without an entry, or an entry for an unknown kind or one that is not a doll, is an error
at load. Local content is excluded from both identities: before ANY authoritative server posing consumes this
selection (including perception, not only hits), it must move to peer-shared scope, covered by the full digest and
identity tests. "Figure" is the code's word for a kind's
poser (`Kind::figure`, `core/src/actors/rigs.rs`).

## 1. Clips: what exists, what is missing, and who chooses

| State | v0.16.0 clip | Fit |
|---|---|---|
| idle | `doll_locomotion/idle` (stand base + 3 oscillators) | good |
| walk | `walk` (1.5 m/s, stride 1.13 m), `run` (4.0 m/s, stride 1.76 m); also `sneak`, `crouch_walk` | good; loops in place, paced by distance |
| jump / fall / land | none | **missing** (skelly-assets 497) |
| dig (break) | `doll_melee/unarmed_strike_jab` (0.45 s, hit at 0.20 s), `unarmed_strike_hook` | a bare-handed punch-to-break, not a dig (498) |
| place | none | **missing** (498) |

Strikes are full-body pose clips (legs in a guard), so they play as an upper-body layer (section 3). Locomotion clips
leave the fingers straight. `player.1`'s clips are not used: retargeting a mob set when the rig's own clips exist adds
a path for nothing. `doll.melee.json` is about 2 MB, of which one clip is resolved.

**Interims, accepted by the owner:** idle, walk and run from the doll's clips; dig as `unarmed_strike_jab`; place plays
the jab; airborne holds the gait phase and blends to the idle. The airborne hold is stated, not defaulted: each
airborne role names either a clip or the hold, so a missing clip is never a silent fallback. When 497 and 498 ship, the
roles name the new clips.

**The roles** are the core's: what the derived motion (section 2) can ask for, idle, the gaits, rising, falling,
landing, break and place. Code owns the set because a mechanism reads it; typed per-kind content selects the clips.

**doll-clips (approved, avatar-inline sheet).** Reuse the existing content and doll loaders. The kind's keyed
`dolls.json` entry names each role, including an explicit clip or `hold` for every airborne role. Remove the
hardcoded production map. Do not duplicate asset frames, speeds or strides, or introduce an animation interpreter.
The schema must reject unknown/missing entries and roles; resolution must check selected names, rigs and clip kinds.
Gaits must be nonempty, bounded by the playback mechanism, unique, and strictly ordered by distinct positive speeds;
positive stride and looping metadata come from the assets. Parsing and cross-file resolution need failure tests.

D-BRIC retains reference role selection for mobs and permits validated per-kind content selection for dolls.
Primitive doll fixtures remain; mob fixtures do not prove doll selection or playback orchestration, which need
mork's own tests. The peer-sharing gate in Presentation content applies before any authoritative posing uses this.
Independent motion mechanisms, tests, review/integration and evidence preparation do not wait on a source choice.

## 2. How animation state reaches clients

**Derive locomotion on each client from replicated state; replicate what cannot be derived: the build action and the
pitch.**

- Instantaneous motion (horizontal speed, facing, grounded/rising/falling) derives purely from `ActorState`
  (`core/src/movement.rs`: `velocity`, `grounded`, `yaw`), already on the wire and quantised alike for all.
  Landing is a transition from the previous support state, not a property of one snapshot. Playback holds that
  history and its clocks; replica tests must exercise the same snapshot stream and persistent state. No new wire
  data is needed for either.
- Break and place cannot be derived (`EditEvent`, `core/src/protocol.rs`, names no actor). The server's `Actor` gains
  its last build: kind, coded as the protocol's own `BREAK`/`PLACE` tags, and the tick it took effect; the wire
  carries kind and age in ticks (saturating). This is **state, not an event**, as D-X64KZJS6PXJEYSZI asks: a lost
  datagram loses nothing (a consequence for that decision, in the Harvest).
- `pitch` joins `MoveInput` and `ActorState` beside `yaw` (65536ths of a turn, signed), so others' bodies bend where the
  player looks and anything aimed later has it.
- Bytes: +4 per actor (pitch 2, kind 1, age 1; no bit-packing), `ACTOR_BYTES` 30 → 34. At 8 players ≈ 64 → 72 kbit/s
  down per client, inside 256; up +0.5 kbit/s. `MAX_DATAGRAM_BYTES` is derived from what QUIC carries (1150 B, task
  0), so `MAX_ACTORS` goes from 37 to 33, above the "eight players and the mobs around them" assert of 31. A full
  datagram at 30 Hz exceeds the 256 kbit/s placeholder; the budget's target is B-2A7BOWBMRMBGMAOP. The wire's golden pin is
  re-pinned, which moves `PROTOCOL_DIGEST`.
- Determinism: presentation is not sim (D-276Z5EFVMZJ73CIW). "Every client shows the same state" holds per tick; phases
  within a loop or an idle may differ by a fraction between clients, with no gameplay meaning (hits will pose from the
  server's state with the same function).
- Prediction: the derivation takes a state and an action, so slice 8 feeds it the predicted own state, slice 9 a
  locally started action. This slice already starts the **own** action at the click (the build the walk hands the
  server) and ignores the server's echo for the own actor; a denied build still plays its swing, intended.
- One rule for every actor (D-PEN2IMC2LDAPWBO2): the derived motion (`actors::motion::Motion`) is kind-independent
  and is the table's per-actor input, replacing the table's former `Locomotion`; `compose::ActorInput` is reshaped
  rather than a second input type being added: what every figure reads (`CommonInput`) and a figure's own
  (`FigureInput::{Mob, Doll}`). Each figure maps it to clips. The crowd's direct calls (`mork_core_actor_set_motion`,
  `start_attack`, `start_flinch`, `set_head_yaw`, through `client/src/crowd.c`) leave the public header once the
  server drives mobs (slice 12): a backlog item before task 3 merges (in the Harvest).

## 3. Clip playback in the composer

- **One table, a figure variant.** The table's `Actor` (`core/src/actors/table.rs`) keeps the shared fields (position,
  derived motion, clocks) and a fixed-size figure state, a variant per figure (mob: gait phase, stance, attack, flinch,
  head yaw; doll: gait phase, support stage, airborne fade, lower-body turn, reverse, later the action). Rows must be grouped by kind in one view (L-DKE6PW55RUZ5O5UH) and the variant is
  fixed size; a second mechanism table would split one view's rows across two tables. Revisit if figures multiply.
- **Doll layers, in order:** idle (oscillators) → gaits blended by speed between the two nearest by their own
  `speedMetresPerSecond`, phase-synchronised on one normalised gait phase advanced by distance over the blended stride
  (at `walk_speed` 5 the player is always on the run) → airborne hold (off the ground the phase holds and one weight
  fades the pose over `dolls.json`'s `airborne.fade_ms` to the support stage's role, rising, falling or landing,
  or the idle where it holds) → lower-body turn (below) → **action layer** (strike frames on the bone
  subtree `dolls.json` names, `spine`, cross-faded in and out, so legs keep walking) → **pitch layer** (pitch shared
  over spine, neck and head by content shares, looking up and looking down each by its own (`pitch.up`, `pitch.down`, D-T4XN34WA533CVCBK), clamped to joint limits as `layers::apply_head_yaw` clamps; an action
  adds the residual pitch at the striking shoulder so the fist meets the aim line at the hit). The mob's head yaw stays
  head yaw; the new layer is named for what it takes.
- **One time base: frame `dt`.** There is no interpolated tick clock, and mob idles already advance by frame `dt`
  (`Actor::advance`'s `idle_time`). Every presentation clock advances by `dt`; a replicated action is re-anchored on
  each snapshot to `age / tick_hz + Remote.age`, as positions already are. A tick clock would only buy idle phases
  equal across clients, which no criterion asks.
- **Where:** the client's pump on the main thread. Estimate ≈ 20 µs per doll (50 bones, slerp blends, no ground fit)
  against 8 µs per mob measured; 9 dolls ≈ 0.2 ms. No worker.
- **Allocation:** rig, mesh and only the mapped clips resolve into the content block; figure state is fixed fields;
  masks are per-bone flags. Nothing grows after freeze.
- **Fixtures:** task 1 found skelly-assets' doll primitives. `tools/fixtures/dolls.mjs` and
  `tools/fixtures/reference.mjs` generate the doll cases consumed by `core/tests/actor_conformance.rs`.
  The assembler's bind boxes are checked by `core/tests/doll.rs`. These are primitive/assembly evidence, not
  evidence of gait blending, actions, pitch or anchoring; mork's tests must hold that orchestration.

## 4. First person: the full body

- **The eye.** The shipped rig has no `eye` (`tools/dollRigExport.mjs` strips it as authoring-only). The only shipped
  eye is the bust's anchors, `eye_left`/`eye_right` in `things/player_bust.model.json`: [±0.036, 0.870, 0.102] in the
  bust frame, so standing 0.838 + 0.870 = **1.708 m**, 0.097 m ahead of the head joint. The core reads the midpoint of
  those anchors, seated on the head bone at rest; skelly-assets 499 asks for the eye in the rig export.
- **Eye height: 1.708 m (owner).** It is in `content/packs/mork.body.libsonnet`, the player kind's
  `habitus.eye_height`, set from 1.6 by task 2's commit that draws the player kind as the doll (`model:
  'skelly.body/player'`), together with its check. The value is the doll's, and the check holds the two together: a
  number copied from it with nothing holding them is the drift PILLARS forbids. The test set's player
  (`content/packs/mork.test.libsonnet`) keeps 1.6: it is drawn as the shambler, and tuning the base set moves no
  pinned test (D-4YGMDV6C6WHJW46H). What follows from the change: the camera (`camera_on_player` with
  the player's habitus from the held content, `mork_core_content`), the reach measured from the eyes on both peers (`core/src/build.rs`), the full digest
  (D-2A5WZM4ZFZPHHUAU); `MorkHabitus::validate` still holds (eye under `height` 1.8, reach 5 under 8 − 1.708).
- **The check is at load, not only a test.** The first-person anchor below needs the camera near the posed eye, so
  the agreement is a limit of that mechanism: the doll load fails when a kind drawn as a doll has an `eye_height` more
  than a named slack (1 cm) from the doll's standing eye, naming both. Tests: the base set loads; a set 2 cm off
  fails with the reason; task 1's doll case holds the pinned doll's standing eye at 1.708 ± 0.001 m, so a release that
  moves it fails there first. This is the owner's "a test that they agree", made to hold for every content set and
  mod as well as the base set.
- **Box height (owner, overarching-2 sheet).** Keep 1.8 m and accept the doll's head clipping under a ceiling.
- **Camera stays the gameplay eye** (feet + `eye_height`), which reach is measured from (D-2A5WZM4ZFZPHHUAU) and the
  aim uses. **The own body is anchored horizontally only:** each pump the core shifts the own row in x and z so its
  posed eye lies on the camera's vertical; vertically the row stands on the feet as any actor's, soles on the ground.
  Anchoring all three axes would float the feet: the run's root spans 0.715-0.841 m (12.6 cm a stride) and looking
  down 60° drops the posed eye ≈ 0.21 m. Vertically the camera then sits up to that much above the posed eye, which is
  safe since head and neck are hidden. No clip-driven bob reaches the view.
- **Hiding: collapse the head and neck bones of the own row.** Both parts are rigid, one bone each, so the pump writes
  their palette entries as a zero rotation at their joint (degenerate triangles inside the neck's base). No vertex
  field, row mask or shader change; the own row stays in its kind's one instanced draw. Which bones collapse is
  `dolls.json`'s `first_person.hides`, checked at load. The region mask (vertex region, per-row mask; two `u32`,
  GLSL 410 has no 64-bit integers; ≈51 regions per doll make a 64 cap tight) is deferred to dressing, which needs
  regions inside a bone. Hiding belongs to the eye pass, not to every pass, once slice 10's flashlight casts shadows
  from a light at the eye, inside the head (a backlog item, in the Harvest).
- **The camera path.** The pump takes an explicit, **nullable first-person eye** (position, yaw, pitch). Only with it
  does the own row anchor and hide; without it (the camera path and its viewpoints, `place_camera` in
  `client/src/window_main.c`; the frame scenario; shots) the own row draws whole, as any actor, so shots can show the
  player from outside.
- **Remotes:** `Remotes::advance` (`capi/src/remotes.rs`) must not ease the anchored own row; the own row's placement
  is the anchor's.
- **Looking down at the legs:** the pitch layer's spine share leans the trunk forward, as the doll's own `lean` bones
  do (pelvis, spine; spine flex to 60°, neck 40°, head 30°), and the horizontal anchor moves the hips back under the
  eye, so the chest falls behind the eye and the feet come into view.
- **Yaw:** the body faces the facing (the own body takes the first-person eye's yaw this frame). Moving sideways turns
  the lower body toward travel within the spine's twist, the spine counter-turning; moving backward plays the gait in
  reverse. No turn-in-place dead zone. The turn is the root bone's, about the vertical through its head, and the
  counter bone (`dolls.json`'s `lower_body.counter_bone`, a child of the root) turns back by as much, so the body
  above keeps the facing; it is limited and rate-bounded as the mob's look is: `lower_body.yaw_limit_degrees` (60 for
  the player, checked at load against the counter bone's twist) and `lower_body.turn_rate_degrees_per_second`. The
  gait reverses past a quarter turn between travel and facing by `REVERSE_SLACK` (10°, `table.rs`) either way, so
  the wire's quantised yaw cannot flicker it; a stop forgets it.
- **Near plane.** A view corner lies `near·√(1 + tan²(fovy/2)(1 + aspect²))` from the eye: 0.174 m at `near_m` 0.1,
  70°, 16:9 (`content/local/view.libsonnet`). A core test sweeps pitch -90°..90° × every mapped clip's phases,
  including the strike's guard frames, at the base set's fov and the widest aspect the test names, and asserts no
  unhidden own-body vertex lies within that radius, and that the own row's soles stay on the ground. The chest top and
  deltoids sit ≈ 0.12-0.2 m from the eye, so expect the test to ask for `near_m` 0.05 (corner 0.087 m); depth
  precision at the 128 m view distance holds. Content may set a fov up to 120° and `near_m` up to 0.125
  (`FOV_Y_DEGREES`, `NEAR_METRES` in `core/src/content/view.rs`), past what the sweep proves; task 6 bounds them by the
  sweep or checks the corner radius at load.
- **Dig and place from the eyes:** the jab enters the lower right of the view, aimed down by the residual pitch.

## 5. C API

Public contract (D-3HPAQES75JLJC2T7): a client draws rows; it never drives player animation.
- `mork_core_actors_pump` gains the nullable first-person eye (a struct: position, yaw, pitch); the camera position it
  takes today stays the placements' origin. A non-null eye with a non-finite value is an error (`BadArgument`).
- The own actor becomes a table row (remotes stop skipping it); nothing marks it for the client.
- `MorkActorVertex`, `MorkActorsView` and `MorkActorMesh` are unchanged in this slice; the API digest follows the header by itself.
- Stays in the core: manifest and rig reading, assembly, the eye, clip choice and every layer, motion derivation, the
  anchor, which bones collapse. Header doc on the new struct.

## 6. Budgets (D-CBCY4M2MH23FPM7A)

- CPU: posing 9 dolls ≈ 0.2 ms estimated; measure the actors system's main-thread p99.
- GPU: ≈ 15k triangles per doll; at the crowd's rate (733k in 5.6 ms) 9 dolls ≈ 1 ms of the 4 ms actors share.
  Measure the own body's fill looking down, where it covers much of the screen.
- Palette: rows are sized to the largest rig (`row_floats` in `Table::new`), so loading the doll grows every crowd row
  to 50 bones (≈ 0.7 MB a frame for 300). Measure the crowd bench at task 2; a per-kind row stride is the fix if it
  shows.
- Load: the manifest, the assembler and the larger content must keep the client's first frame within 3 s; measure at
  task 2.
- Server: no posing; bandwidth as in section 2, measured with 8 scripted players.
- Memory: the content block grows by the doll mesh (≈ 1.5 MB) and its few clips; stated at freeze.

## 7. Tasks, in order

Each task is a child unit of this slice on a branch of its own; PLAN.md holds each one's criteria, and task 1's scope and test plan.

0. **datagram** (done, merged 2fc2d07): the ceiling from the transport.
1. **doll-load:** the manifest beside the asset packs and every kind resolved from it; `skelly.body` pinned; the doll
   reference found; rig, eye and mapped clips resolved; every fault an error at load.
2. **doll-mesh:** the assembler; the player kind drawn as the idle doll; eye height, box height, the load check;
   crowd bench and load time measured.
3. **locomotion:** the derived motion (`actors::motion::Motion`) replaces the table's `Locomotion`; gaits, airborne
   hold, lower-body turn, reverse.
4. **pitch:** `pitch` on the wire and the pitch layer.
5. **action:** the server's build state, the wire record, the protocol bump, the action layer.
6. **first-person:** own row, nullable eye, horizontal anchor, bone collapse, own action at the click, the sweep test.
7. **measure:** 8 animated players on the reference machine; perf line; the owner judges shots and feel.

## Risks

- The assembler reads thing-format GLBs (node chains, mirrored sites, materials), new to mork; seat errors are
  subtle. The bind-box check and shots catch them.
- Reading the manifest at content load costs load time; it is parsed once, for the fields a kind needs.
- Missing clips leave jump and place weak until skelly-assets ships them.
- `walk_speed` 5 m/s is faster than the run is drawn for (4 m/s): feet stay planted but the cadence is quick.
- The doll is bare skin; dressing is a follow-on slice that brings the region mask.

## For the owner

Clip selection is approved as typed content (section 1). The closer shot is delivered; the assembly judgement is on
the standing-close sheet (answered: changes, proportions against the terrain; doll-mesh follows it up).
The box stays 1.8 m and criterion 2 permits interim motions, per the owner's overarching-2 answers.
To judge in play (task 7): no head bob, cadence at 5 m/s, look-down lean, strafing legs; shots of first person (ahead,
down, walking, digging, placing) and of another player idle, walking, running, airborne, digging, placing.
