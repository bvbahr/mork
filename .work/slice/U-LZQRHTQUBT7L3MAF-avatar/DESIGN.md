# slice/avatar — design

Designer pass, 2026-12-08, amended after the Fable review. Read: the slice STATE, milestone PLAN, the named decisions,
`core/src/actors/*`, `capi/src/{actors,remotes}.rs`, `client/src/{crowd,camera,dig,window_main}.c`,
`server/src/actors.rs`, `core/src/protocol.rs`, `core/src/movement.rs`, origin/slice/content (`core/src/content/
{actors,body}.rs`, `content/packs/*`), skelly-assets at v0.16.0 (the pin) and a v0.17.0 build of `skelly.body`,
skelly's `presentation/src/render/{playerFigure,ownBodyClip}.ts` and `engine/src/core/playerLookPose.ts` (deadvox's
first-person body).

## 0. What the player doll is, and what that means for the core

**The doll is not a mob.** `skelly.body` ships two things:

- `actors/player.1.{body,clips,glb}`: an 18-bone mobgen humanoid, "Player animation clips". Its GLB is a mobgen mesh,
  not the doll; the current composer could load it, but drawing it fails criterion 1.
- **The player doll** (manifest `dolls[id=player]`): five voxel part models (`player_bust`, `_arm`, `_leg`,
  `_clavicle`, `_thumb`, ≈15k triangles assembled) seated on a 50-bone rig, `motions/doll.rig.json` (revision 15:
  fingers, clavicles, joint limits), each bone's `bind` naming model, part node, site, mirror and rest. Its clips are
  `motions` files on that rig: `doll.locomotion.json`, `doll.melee.json` (also `doll.guns.json`).

So the core needs a reader for `doll.rig.json`, a **doll assembler** (part GLBs, thing-format node chains, seated by
`bind`, mirrored copies with reversed winding, colour from material) and a doll figure beside the mob `Humanoid`. The
doll fits `MAX_BONES` (50 of 64); its frames are pre-grounded (root height baked, barefoot), so no ground fit runs.
Doll clip frames have the mob pose clips' shape (root plus quaternions by bone), so sampling is shared.

**An assembled-doll export from skelly-assets** (one actor-format GLB, bone per vertex) would remove the assembler now.
Recommended against, offered to the owner: dressing seats worn pieces on the same bones by the same `bind` data
(`bind.wears.rest`, skelly-assets 0012), so mork needs the seating mechanism anyway, and the rig is already the
shipped contract for it.

**D-L5Z3CAXLHO5IQNRE's Why is false.** It says the doll "needs no second rig, clip format or conformance set". The doll
is a second rig and a second mesh format, and needs conformance cases of its own; only the clip frame shape is shared.
Proposed amendment: Why becomes "skelly's clips, holds and joint limits are authored for this doll and its garments fit
it; posing it needs a doll rig reader and assembler beside the mob path, and the composer's primitives are shared";
Consequences gain the assembler and doll fixtures; its ref `content/actors.json` goes stale with slice/content and
moves to the kind content. The owner is asked again on the sheet, since the call was made on the false premise.

**Content** (on slice/content's shape): the single top-level `pack` cannot serve two packs. A kind's model becomes a
tagged form naming the manifest's own ids, `{ mob: 'skelly.bestiary/shambler' }` or `{ doll: 'player' }`, with pack
and paths read from the pinned manifest. That stays in `ActorsContent` (peer-shared, structural). Everything only
presentation reads (role-to-clip map, gait and pitch shares, cross-fade times, first-person hides) goes in a
**client-local** content file keyed by kind (local scope, not identity-hashed), so tuning it never changes the
handshake; it moves to shared scope when the server poses (hits). The pin and `shared/assets` gain `skelly.body`
(present at v0.16.0). Align with the content lead before task 2 lands.

## 1. Clips: what exists, what is missing

| State | v0.16.0 clip | Fit |
|---|---|---|
| idle | `doll_locomotion/idle` (stand base + 3 oscillators) | good |
| walk | `walk` (1.5 m/s, stride 1.13 m), `run` (4.0 m/s, stride 1.76 m); also `sneak`, `crouch_walk` | good; loops in place, paced by distance |
| jump / fall / land | none | **missing** |
| dig (break) | `doll_melee/unarmed_strike_jab` (0.45 s, hit at 0.20 s), `unarmed_strike_hook` | a bare-handed punch-to-break, not a dig |
| place | none | **missing** |

Strikes are full-body pose clips (legs in a guard), so they play as an upper-body layer (section 3). Locomotion clips
leave the fingers straight. `player.1`'s clips are not used: retargeting a mob set when the rig's own clips exist adds
a path for nothing. `doll.melee.json` is about 2 MB, of which one clip is resolved.

**Recommendation:** idle, walk and run from the doll's clips; dig as `unarmed_strike_jab`; **ask skelly-assets** (owner
approves) for `jump`, `fall`, `land`, a `place` (reach and set, with a hit time), a bare-handed `dig`, relaxed hands in
locomotion, and **the eye in the export** (section 4). Interim until they ship: airborne freezes the gait phase and
blends to the idle; place plays the jab. **Owner call:** accept the interims, or hold those criteria for the clips.

## 2. How animation state reaches clients

**Derive locomotion on each client from replicated state; replicate what cannot be derived: the build action and the
pitch.**

- Locomotion (idle, walk/run, rising, falling, landing) is a pure core function of `ActorState` (`velocity`,
  `grounded`, `yaw`), already on the wire and quantised alike for all; no new data.
- Break/place cannot be derived (`EditEvent` names no actor). The server's `Actor` gains its last build: kind, coded
  as the protocol's own `BREAK`/`PLACE` tags, and the tick it took effect; the wire carries kind and age in ticks
  (saturating). This is **state, not an event**, as D-X64KZJS6PXJEYSZI asks: a lost datagram loses nothing. Record
  that as a consequence there.
- `pitch` joins `MoveInput` and `ActorState` beside `yaw` (65536ths of a turn, signed), so others' bodies bend where the
  player looks and anything aimed later has it.
- Bytes: +4 per actor (pitch 2, kind 1, age 1; no bit-packing), 34 B. At 8 players ≈ 64 → 72 kbit/s down per client,
  inside 256; up +0.5 kbit/s. Task 0 (merged 2fc2d07) derives the ceiling from what QUIC carries, 1150 B, so 37
  actors fit at 30 B and 33 at 34 B, above the "eight players and the mobs around them" assert of 31. A full datagram
  at 30 Hz exceeds the 256 kbit/s placeholder; the budget's target is B-2A7BOWBMRMBGMAOP. Protocol version bumps.
- Determinism: presentation is not sim (D-276Z5EFVMZJ73CIW). "Every client shows the same state" holds per tick; phases
  within a loop or an idle may differ by a fraction between clients, with no gameplay meaning (hits will pose from the
  server's state with the same function).
- Prediction: the derivation takes a state and an action, so slice 8 feeds it the predicted own state, slice 9 a
  locally started action. This slice already starts the **own** action at the click (the build the walk hands the
  server) and ignores the server's echo for the own actor; a refused build still plays its swing, intended.
- One rule for every actor (D-PEN2IMC2LDAPWBO2): the derived motion is kind-independent and **replaces** `Locomotion`
  (`table.rs:25`) as the table's per-actor input; `ActorInput` (`compose.rs:14`) is reshaped to take it rather than a
  second input type being added. Each figure maps it to clips. The crowd's direct calls (`set_locomotion`,
  `start_attack`, `start_flinch`, `set_head_yaw`) are backlogged before task 3 merges (bench scaffolding off the public
  header once the server drives mobs, slice 12).

## 3. Clip playback in the composer

- **One table, a figure variant.** The table's `Actor` (`table.rs:108`) keeps the shared fields (position, derived
  motion, clocks) and a fixed-size figure state, a variant per figure (mob: stance, attack, flinch, head yaw; doll:
  gait phase, action, blends). Rows must be grouped by kind in one view and the variant is fixed size; a second
  mechanism table would split one view's rows across two tables. Revisit if figures multiply.
- **Doll layers, in order:** idle (oscillators) → gaits blended by speed between the two nearest by their own
  `speedMetresPerSecond`, phase-synchronised on one normalised gait phase advanced by distance over the blended stride
  (at `walk_speed` 5 the player is always on the run) → airborne hold → **action layer** (strike frames on the bone
  subtree content names, `spine`, cross-faded in and out, so legs keep walking) → **pitch layer** (pitch shared over
  spine/neck/head by content shares, clamped to joint limits as `apply_head_yaw` clamps; an action adds the residual
  pitch at the striking shoulder so the fist meets the aim line at the hit). "Look" stays the build's aim
  (`build::Look`) and the mob's head yaw stays head yaw; the new layer is named for what it takes.
- **One time base: frame `dt`.** There is no interpolated tick clock, and mob idles already advance by frame `dt`
  (`table.rs:167`). Every presentation clock advances by `dt`; a replicated action is re-anchored on each snapshot to
  `age / tick_hz + Remote.age`, as positions already are. A tick clock would only buy idle phases equal across clients,
  which no criterion asks.
- **Where:** the client's pump on the main thread. Estimate ≈ 20 µs per doll (50 bones, slerp blends, no ground fit)
  against 8 µs per mob measured; 9 dolls ≈ 0.2 ms. No worker.
- **Allocation:** rig, mesh and only the mapped clips resolve into the content block; figure state is fixed fields;
  masks are per-bone bools. Nothing grows after freeze.
- **Fixtures (unverified, task 1 settles it):** the primitives stay held to skelly-assets' JavaScript, but
  `reference.mjs` is mob-format and exports no doll poser, so whether doll sampling, FK and seating can be held to a
  reference is open. Task 1 opens by finding it: candidates are skelly-assets' `tools/dollRig.mjs` and
  `site/kinematics.mjs`, and skelly's `playerFigure.ts` (skelly is in `reference.pin`) as cross-check. If none poses the
  doll from its rig, the doll path is held by mork's tests and the bind-box check, recorded as such. The orchestration
  (gait blend, action mask, pitch shares, anchoring) is mork's in any case, held by mork's tests. Record as a decision;
  it amends D-BRIC4XEFD4VCJ7SO's "clips chosen by role as the reference picks them": doll motions have no role groups,
  so **client content maps role to clip**, never code.

## 4. First person: the full body

- **The eye.** The shipped rig has no `eye` (`tools/dollRigExport.mjs` strips it as authoring-only). The only shipped
  eye is the bust's anchors, `eye_left`/`eye_right` in `things/player_bust.model.json`: [±0.036, 0.870, 0.102] in the
  bust frame, so standing 0.838 + 0.870 = **1.708 m**, 0.097 m ahead of the head joint. The core reads the midpoint of
  those anchors, seated on the head bone; the request to skelly-assets asks for the eye in the rig export.
- **Eye height (owner call).** Content has `eye_height` 1.6, `height` 1.8; the doll's eye is 1.708 m, crown ≈ 1.83 m.
  Recommendation: raise the player kind's `eye_height` to 1.71 and `height` to ≥ 1.85 (under a 2 m gap), with a test
  that `eye_height` matches the doll's standing eye within 1 cm. Scaling the doll would break fixtures and garment fit.
- **Camera stays the gameplay eye** (feet + `eye_height`), which reach is measured from (D-2A5WZM4ZFZPHHUAU) and the
  aim uses. **The own body is anchored horizontally only:** each pump the core shifts the own row in x and z so its
  posed eye lies on the camera's vertical; vertically the row stands on the feet as any actor's, soles on the ground.
  Anchoring all three axes would float the feet: the run's root spans 0.715-0.841 m (12.6 cm a stride) and looking
  down 60° drops the posed eye ≈ 0.21 m. Vertically the camera then sits up to that much above the posed eye, which is
  safe since head and neck are hidden. No clip-driven bob reaches the view.
- **Hiding: collapse the head and neck bones of the own row.** Both parts are rigid, one bone each, so the pump writes
  their palette entries as a zero rotation at their joint (degenerate triangles inside the neck's base). No vertex
  field, row mask or shader change; the own row stays in its kind's one instanced draw. Which bones collapse is client
  content (`first_person.hides`), checked at load. The region mask (vertex region, per-row mask; two `u32`, GLSL 410
  has no 64-bit integers; ≈51 regions per doll make a 64 cap tight) is deferred to dressing, which needs regions inside
  a bone. Backlog for slice 10: hiding belongs to the eye pass, not to every pass, since its flashlight shadow is a
  light at the eye, inside the head.
- **Path camera.** The pump takes an explicit, **nullable first-person eye** (position, yaw, pitch). Only with it does
  the own row anchor and hide; without it (`window_main.c:202-209`'s path camera, the frame scenario, shots) the own
  row draws whole, as any actor, so shots can show the player from outside.
- **Remotes:** `Remotes::advance` must not ease the anchored own row; the own row's placement is the anchor's.
- **Looking down at the legs:** the pitch layer's spine share leans the trunk forward, as the doll's own `lean` bones
  do (pelvis, spine; spine flex to 60°, neck 40°, head 30°), and the horizontal anchor moves the hips back under the
  eye, so the chest falls behind the eye and the feet come into view.
- **Yaw:** the body faces the facing (the own body takes the first-person eye's yaw this frame). Moving sideways turns
  the lower body toward travel within the spine's twist (content cap, e.g. 60°), the spine counter-turning; moving
  backward plays the gait in reverse. No turn-in-place dead zone.
- **Near plane.** A view corner lies `near·√(1 + tan²(fovy/2)(1 + aspect²))` from the eye: 0.174 m at `near_m` 0.1,
  70°, 16:9. A core test sweeps pitch -90°..90° × every mapped clip's phases, including the strike's guard frames, at
  the widest supported fov and aspect, and asserts no unhidden own-body vertex lies within that radius, and that the
  own row's soles stay on the ground. The chest top and deltoids sit ≈ 0.12-0.2 m from the eye, so expect the test
  to ask for `near_m` 0.05 (corner 0.087 m); depth precision at 128 m holds.
- **Dig/place from the eyes:** the jab enters the lower right of the view, aimed down by the residual pitch.

## 5. C API

Public contract (D-3HPAQES75JLJC2T7): a client draws rows; it never drives player animation.
- The pump gains the nullable first-person eye (a struct: position, yaw, pitch); the camera position it takes today
  stays the placements' origin.
- The own actor becomes a table row (remotes stop skipping it); nothing marks it for the client.
- `MorkActorVertex`, `MorkActorsView` and `MorkActorMesh` are unchanged in this slice.
- Stays in the core: manifest and rig reading, assembly, the eye, clip choice and every layer, motion derivation, the
  anchor, which bones collapse. Header doc on the new struct.

## 6. Budgets (D-CBCY4M2MH23FPM7A)

- CPU: posing 9 dolls ≈ 0.2 ms estimated; measure the actors system's main-thread p99.
- GPU: ≈ 15k triangles per doll; at the crowd's rate (733k in 5.6 ms) 9 dolls ≈ 1 ms of the 4 ms actors share.
  Measure the own body's fill looking down, where it covers much of the screen.
- Palette: rows are sized to the largest rig (`row_floats`, `table.rs:225`), so loading the doll grows every crowd
  row to 50 bones (≈ 0.7 MB a frame for 300). Measure the crowd bench at task 2; a per-kind row stride is the fix if
  it shows.
- Load: the assembler and the larger content must keep the client's first frame within 3 s; measure at task 2.
- Server: no posing; bandwidth as in section 2, measured with 8 scripted players.
- Memory: content block grows by the doll mesh (≈ 1.5 MB) and its few clips; stated at freeze.

## 7. Tasks, in order

0. **datagram:** the ceiling becomes its own constant from the transport; `MAX_DIGESTS` derives from it; a test on a
   real connection holds `max_datagram_size() >= ceiling` (`Ticker::send` reads too-large as gone); the server block's
   lane buffers are restated. *Done when:* the test passes and the actors assert holds at the new size.
1. **doll-load** (after content merges): find the doll reference (section 3); pin and assets gain `skelly.body`;
   tagged model forms; `doll.rig.json`, the eye anchors and the mapped motions resolved. *Done when:* doll cases pass
   in CI against whatever reference task 1 names, or the decision says none exists; a wrong rig revision or an unmapped
   role fails at load.
2. **doll-mesh:** the assembler; the player kind drawn as the idle doll; eye/height content and its test; crowd bench
   and load time measured. *Done when:* every assembled vertex lies in its bone's shipped `bind.box`; a shot of the
   standing doll. Between tasks 2 and 3 remotes glide idle, so this stays on the branch.
3. **locomotion:** the derived motion replaces `Locomotion`; doll gaits, airborne hold, lower-body turn, reverse;
   remotes feed it. *Done when:* two replicas fed the same snapshot stream derive identical states per tick; a scenario
   takes a scripted player through idle, walk, run, jump; shots from a second client.
4. **pitch:** `pitch` in `MoveInput`/`ActorState`; the pitch layer. *Done when:* another client's doll bends to a
   scripted player's pitch; shots.
5. **action:** server build state, wire record, protocol bump, the action layer. *Done when:* a second and a third
   client see break and place on the tick the edit lands, alike; 8-player bandwidth measured; shots.
6. **first-person:** own row, nullable eye, horizontal anchor, bone collapse, own action at the click, the sweep test.
   *Done when:* the sweep passes; shots ahead, down at the legs, walking, digging, placing.
7. **measure:** frame scenario with 8 animated players on rob1 (actors CPU and GPU, own-body fill); perf line; owner
   judges shots and feel.

## Risks

- The assembler reads thing-format GLBs (node chains, mirrored sites, materials), new to mork; seat errors are
  subtle. The bind-box check and shots catch them.
- No reference may pose the doll; then its path rests on mork's own tests.
- Depends on slice/content's kind shape; the tagged model form and the local presentation file change it.
- Missing clips leave jump and place weak until skelly-assets ships them.
- `walk_speed` 5 m/s is faster than the run is drawn for (4 m/s): feet stay planted but the cadence is quick.
- The doll is bare skin; dressing is a follow-on slice that brings the region mask.

## For the owner to judge or decide

D-L5Z3CAXLHO5IQNRE re-asked on its corrected premise (section 0); assembled-doll export or mork's assembler
(section 0); eye and body height (section 4); interim clips vs waiting, and the request list to skelly-assets,
including the eye in the export (section 1); the protocol additions and the datagram ceiling (section 2); a default
outfit before the playable session or not; feel in play: no head bob, cadence at 5 m/s, look-down lean, strafing legs;
shots of first person (ahead, down, walking, digging, placing) and of another player idle, walking, running, airborne,
digging, placing.
