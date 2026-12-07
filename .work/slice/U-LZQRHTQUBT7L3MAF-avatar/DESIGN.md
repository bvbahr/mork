# slice/avatar — design

Designer pass, 2026-12-08. Read: the slice STATE, milestone PLAN, the named decisions, `core/src/actors/*`,
`capi/src/{actors,remotes}.rs`, `client/src/{crowd,camera,dig}.c`, `server/src/actors.rs`, `core/src/protocol.rs`,
`core/src/movement.rs`, origin/slice/content (`core/src/content/{actors,body}.rs`, `content/packs/*`), skelly-assets at
v0.16.0 (pin) and a v0.17.0 build of `skelly.body`, skelly's `presentation/src/render/playerFigure.ts`,
`ownBodyClip.ts` and `engine/src/core/playerLookPose.ts` (deadvox's first-person body).

## 0. What the player doll is, and what that means for the core

The finding that shapes everything: **the doll is not a mob.** skelly-assets ships two things in `skelly.body`:

- `actors/player.1.{body,clips,glb}`: a mobgen humanoid row (18 bones) titled "Player animation clips". Its GLB is a
  mobgen mesh, not the doll. The current composer could load it unchanged, but drawing it would not meet criterion 1.
- **The player doll** (manifest `dolls[id=player]`): five part models (`player_bust`, `_arm`, `_leg`, `_clavicle`,
  `_thumb`, ~15k triangles assembled) seated on a 50-bone rig, `motions/doll.rig.json` (revision 15, with fingers,
  clavicles, joint limits, `eye`), each bone's `bind` naming the model, part node, site, mirror and rest. Its clips are
  separate `motions` files on that rig: `doll.locomotion.json` and `doll.melee.json` (also `doll.guns.json`).

So the slice needs, in the core: a rig reader for `doll.rig.json`, a **doll assembler** (part GLBs seated on bones by
`bind`, mirrored copies with reversed winding, colour from material, a region index per vertex), and a doll figure
beside the mob `Humanoid`. The assembler is not throwaway: dressing (worn pieces seated by `bind.wears.rest`, hidden by
`covers`, skelly-assets 0012) is the same mechanism. The doll fits `MAX_BONES` (50 of 64). Doll frames are pre-grounded
(root height baked, barefoot), so no ground fit runs.

Content (on slice/content's shape): the actors content's single top-level `pack` cannot serve both packs. A kind's
model becomes a tagged form naming the manifest's own ids, e.g. `{ mob: 'skelly.bestiary/shambler' }` or
`{ doll: 'player', motions: ['doll_locomotion', 'doll_melee'] }`; pack and file paths come from the pinned manifest,
not from a layout mork restates. The pin and `shared/assets` gain `skelly.body` (present in v0.16.0; no release bump
needed). Align with the content lead before task 1 lands.

## 1. Clips: what exists, what is missing

| State | v0.16.0 clip | Fit |
|---|---|---|
| idle | `doll_locomotion/idle` (stand base + 3 oscillators) | good |
| walk | `walk` (1.5 m/s, stride 1.13 m), `run` (4.0 m/s, stride 1.76 m); also `sneak`, `crouch_walk` | good; loops in place, paced by distance |
| jump / fall / land | none | **missing** |
| dig (break) | `doll_melee/unarmed_strike_jab` (0.45 s, hit at 0.20 s), `unarmed_strike_hook` | usable as a bare-handed punch-to-break; not a dig |
| place | none | **missing** |

Notes: strikes are full-body pose clips (legs in a guard), so they play as an upper-body layer (section 3). Locomotion
clips leave the fingers at rest (straight); strikes close them. `player.1`'s clips (absorbed onto the doll by bone
mapping) are not used: retargeting a mob set when the rig's own clips exist adds a path for nothing.

**Recommendation:** ship idle/walk/run from the doll's clips, dig as `unarmed_strike_jab`, and **ask skelly-assets**
(owner approves) for doll_locomotion `jump` (take-off), `fall` (airborne loop or held pose), `land` (finite);
a `place` clip (reach forward and set, finite, with a hit time); a bare-handed `dig` (downward break swing, later per
wield class); optionally relaxed hands in the locomotion clips. Until they ship: airborne holds the gait phase frozen
and blends to the idle (no invented pose authored in mork), place plays the jab. **Owner call:** accept those interims,
or hold the slice's jump/place criterion for the clips.

## 2. How animation state reaches clients

**Recommendation: derive locomotion on each client from replicated state; replicate two small things that cannot be
derived: the action and the look pitch.**

- Locomotion (idle, walk/run, airborne rising/falling, landing) is a pure core function of `ActorState`
  (`velocity`, `grounded`, `yaw`), already on the wire, quantised identically for everyone. Same snapshot at the same
  tick gives the same state on every client; no new data.
- Dig/place cannot be derived: `EditEvent` carries no actor, and inferring "who" from position is guesswork. The
  server's `Actor` gains an **action**: kind (none/break/place) and the tick it took effect; the wire carries kind
  plus age in ticks (saturating), which is state, not an event, so a lost datagram loses nothing
  (D-X64KZJS6PXJEYSZI) and every client derives the same clip time, `(age + tick fraction) / tick_hz`.
- Look pitch is not on the wire (only yaw; pitch rides a build's `Look`). Add `pitch` to `MoveInput` and `ActorState`,
  as `yaw` is (65536ths of a turn, signed), so others' heads, spines and strikes aim where the player looks, and the
  server has it for anything aimed later.
- Bandwidth at 8 players: `Actors` is 26 + 30 B/actor at 30 Hz, ≈ 64 kbit/s down per client today; the record grows by
  3 B (pitch 2, action 1 with kind folded into the flags byte by narrowing incarnations to 5 bits), +5.8 kbit/s, well
  inside 256. Up: +0.5 kbit/s. But `MAX_ACTORS` falls from 31 to 28 against the "eight players and the mobs around
  them" assert: the datagram ceiling is today derived from the digest message (962 B), not from what QUIC carries
  (~1150 B at quinn's 1200 MTU). **Make the ceiling its own constant from the transport** and keep the assert.
  Protocol version bumps.
- Determinism: presentation is not sim (D-276Z5EFVMZJ73CIW binds the sim). "Same state on every client" holds per
  tick; the gait's phase within a loop is integrated per frame and may differ by a fraction between clients, with no
  gameplay meaning (hits, when they come, pose from the server's state with the same function).
- Prediction later: the derivation takes an `ActorState` and an action, so slice 8 feeds it the predicted own state
  and slice 9 a locally started action, unchanged. This slice already starts the **own** action at the click (from the
  build the walk hands the server), so first person never waits a round trip; the server's echo is ignored for the
  own actor.
- One rule for every actor (D-PEN2IMC2LDAPWBO2): the derivation is kind-independent (`ActorMotion`: speed, heading,
  airborne, vertical speed, action and its time, look); each figure (mob, doll) maps it to clips. Mobs move to it when
  the server drives them (slice 12); the crowd's direct calls stay as bench scaffolding until then (backlog: move them
  off the public header).

## 3. Clip playback in the composer

- **Layers, in order:** idle stance (oscillators on the tick clock) → gait loops blended by speed between the two
  nearest by their own `speedMetresPerSecond`, phase-synchronised on one normalised gait phase advanced by distance over
  the blended stride (feet keep pace; no `idleBlendSpeed` on doll walks, so the walk-to-idle blend uses the slowest
  gait's speed) → airborne blend → **action layer** (strike frames on a bone subtree named in content, `spine` by
  default, cross-faded in and out over a content time, so legs keep walking) → **look layer** (pitch shared over
  spine/neck/head by content shares, held to each joint's limits as `apply_head_yaw` already does; an action adds the
  residual pitch at the striking shoulder so the fist meets the aim line at the hit).
- **Time base:** oscillators and actions on the server tick clock as the session knows it (interpolated), so idles and
  strikes line up across clients; gaits by distance; cross-fade easing by frame `dt`.
- **Where:** the client's pump on the main thread, as today. Estimate ≈ 20 µs per doll (50 bones, a few slerp blends,
  no ground fit) against 8 µs per mob measured; 9 dolls ≈ 0.2 ms, far inside 3 ms per system. No worker.
- **Allocation:** rig, mesh, and only the clips content maps are resolved into the content block at load (as
  `rig.rs` keeps only role clips; `doll.melee.json` is 2.5 MB of which one clip is used); per-actor layer state is
  fixed fields in the table's `Actor`; masks are per-bone bools in the content block. Nothing grows after freeze.
- **Fixtures:** the primitives (clip sampling, oscillators, slerp blend, FK, joint clamp) stay held to skelly-assets'
  JavaScript; extend `tools/fixtures` with doll cases (its clips sampled and FK'd on `doll.rig.json` by the reference's
  own `sampleClip`/`boneTransforms`) so the doll's data path is held too. The orchestration (gait blend, action mask,
  look shares, anchoring) is mork's: skelly-assets leaves it to the game and has no reference for it, so it is held by
  mork's own tests. Record this as a decision; it also amends D-BRIC4XEFD4VCJ7SO's "clips chosen by role as the
  reference picks them": doll motions are named clips with no role grouping, so **mork content maps role to clip**
  (idle, gaits, break, place, later jump/fall/land), never code.

## 4. First person: the full body

- **Camera stays the gameplay eye** (feet + `eye_height`), which the server measures reach from (D-2A5WZM4ZFZPHHUAU)
  and the aim ray uses. **The own body is anchored to it:** each pump the core shifts the own row so its posed eye
  (head bone × rig `eye`) lands exactly on the camera. By construction the camera never enters the head, the view has
  no clip-driven bob, and aim and view agree. Cost: the drawn feet slide a few centimetres against the ground under the
  gait's head bob, invisible from 1.7 m. Deadvox instead puts the camera at the posed eye (bob, eye ≠ aim origin);
  not chosen.
- **Hide** the `head` and `neck` parts (hair is in the head part; a bare neck stump would show at the top of a downward
  view). Hiding uses 0012's vocabulary (a part name, or `part#piece` region): each vertex carries its **region index**,
  each row a **hidden-region mask**, and the vertex shader drops hidden vertices, so the own body stays in its kind's
  one instanced draw. The same mask is how dressing hides covered regions later. The list is content on the player
  kind (`first_person.hides`), checked against the rig's regions at load.
- **Looking down at the legs:** the look layer's spine share leans the trunk forward as the doll's own `lean` bones do
  (pelvis, spine within limits; spine flex reaches 60°, neck 40°, head 30°), and anchoring moves the hips back under
  the fixed eye, so the chest falls behind the eye and the feet come into a downward view. Shares are content, judged
  in shots.
- **Yaw:** the body faces the look yaw (the actor's `yaw` is the input's facing; the own body takes the camera's this
  frame). Moving sideways turns the lower body toward travel within the spine's twist (±80°, content cap, e.g. 60°) with
  the spine counter-turning; moving backward plays the gait loop in reverse. No turn-in-place dead zone in this slice.
- **Near plane:** 0.1 m today. Nearest drawn geometry after hiding is the chest top and deltoids, roughly 0.12-0.2 m from
  the eye. An automated core test sweeps pitch -90°..90° × every used clip's phases and asserts no unhidden own-body
  vertex lies within `near_m` of the eye. Lower near to 0.05 m only if that test or a shot demands it.
- **Dig/place from the eyes:** the jab enters the lower right of the view, aimed down by the residual pitch; place the
  same until a place clip ships.
- **Eye height:** the doll's standing eye is ≈ 1.708 m (root 0.838 + head joint 0.729 + eye 0.142), 0.08 m forward;
  its crown ≈ 1.83 m. Content has `eye_height` 1.6, `height` 1.8. Anchoring hides the mismatch in view, but the reach
  origin and the box would be wrong for this body. **Owner call; recommendation:** raise the player kind's
  `eye_height` to the doll's and `height` to ≥ 1.85 (still under a 2 m gap), with a test that the player kind's
  `eye_height` matches its model's standing eye within 1 cm. Scaling the doll instead would break fixtures and
  garment fit.

## 5. C API

Public contract (D-3HPAQES75JLJC2T7): a client draws rows; it never drives player animation.
- `MorkActorVertex` gains `region`; `MorkActorsView` gains a per-row hidden-region mask (two `uint32_t` or one
  `uint64_t`); the load refuses a kind with more than 64 regions.
- The pump takes the camera's look with its eye (`yaw`, `pitch`), so the core can pose and anchor the own body this
  frame; pitch otherwise reaches the core through `MoveInput` with the walk's input.
- The own actor is now a table row (remotes stop skipping it); nothing marks it for the client: anchoring and the hide
  mask are already in its placement and mask.
- Stays in the core: manifest and rig reading, doll assembly, clip choice and every layer, motion derivation, the
  anchor, which regions hide. Header doc on each new field.

## 6. Budgets (D-CBCY4M2MH23FPM7A)

- CPU: posing 9 dolls ≈ 0.2 ms estimated; measure the actors system's main-thread p99 in the frame scenario.
- GPU: ≈ 15k triangles per doll; at the crowd's measured rate (733k triangles in 5.6 ms) 9 dolls ≈ 1 ms of the 4 ms
  actors share. The own body is near the eye and can cover much of the screen looking down: measure fill there.
- Palette: rows are sized to the largest rig, so the 300-mob crowd bench rows grow from mob to 50 bones (≈ 0.7 MB a
  frame upload). Measure; if it shows, give each kind its own row stride (backlog, perf).
- Server: no posing; tick cost unchanged apart from the action field. Bandwidth as in section 2, measured with 8
  scripted players.
- Memory: content block grows by the doll mesh (≈ 1.5 MB) and its few clips; state the footprint at freeze.
- Measure: frame scenario on rob1 with 8 animated players plus the own body (scripted clients walking, jumping,
  digging), timer queries for the actors pass, named-system CPU, server send rate per client.

## 7. Tasks, in order

1. **doll-load** (after content merges): pin and assets content gain `skelly.body`; kind model forms (mob, doll) from
   the manifest; `doll.rig.json` and the mapped motions resolved into the content block; doll fixture cases.
   *Done when:* doll conformance cases pass in CI; a wrong rig revision or an unmapped role is a load error.
2. **doll-mesh:** the assembler (seats, mirrors, winding, material colour, region per vertex); the player kind drawn as
   the idle doll; eye/height content aligned with its test. *Done when:* every assembled vertex lies in its bone's
   shipped `bind.box`; a shot of the standing doll (owner).
3. **locomotion:** `ActorMotion` derivation in core; doll figure gait blend, airborne hold, lower-body turn, reverse;
   remotes feed it. *Done when:* a core test shows two replicas fed the same snapshot stream derive identical states per
   tick; a scenario walks a scripted player through idle, walk, run, jump; shots of each from a second client.
4. **actions-and-look:** `pitch` in `MoveInput`/`ActorState`; server action state; wire record and datagram ceiling;
   protocol bump; action layer and look layer. *Done when:* a scenario shows a second client seeing break and place
   on the tick the edit lands, the same on two clients; 8-player bandwidth measured under budget; shots.
5. **first-person:** own row, anchoring, region mask in the shader, own action at the click, the near-plane sweep
   test. *Done when:* the sweep test passes; shots looking ahead, down at the legs, walking, digging, placing.
6. **measure:** the frame scenario with 8 animated players on rob1; perf line; owner judges shots and feel in play.

## Risks

- The assembler reads thing-format GLBs (node chains, mirrored sites, materials), a format mork has not read; seat
  errors are subtle. The bind-box check and shots catch them.
- Depends on slice/content's kind shape; the tagged model form changes it.
- Missing clips leave jump and place weak until skelly-assets ships them.
- `walk_speed` 5 m/s is faster than the run is drawn for (4 m/s): distance pacing keeps the feet planted but the cadence
  is quick. **Owner feel call:** retune `walk_speed` or ask for a faster gait.
- The doll is bare skin (no garments). Dressing it is a follow-on slice that reuses the region mask. **Owner call:**
  whether a default outfit is wanted before the playable session.

## For the owner to judge or decide

Eye and body height (section 4); interim clips vs. waiting, and the request list to skelly-assets (section 1); the
protocol additions (pitch, action) and the datagram ceiling (section 2); feel in play: no head bob, walk/run cadence at
5 m/s, look-down lean, strafing legs; shots: first person (ahead, down, walking, digging, placing) and another player
idle, walking, running, airborne, digging, placing.
