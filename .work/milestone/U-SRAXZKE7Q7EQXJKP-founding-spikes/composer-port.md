# Sizing the live actor composer port (D-RU4GBQ3TL5VLVQQ4)

Research only. Paths: `SA` = /home/agent2/devel/skelly-assets (HEAD v0.16.0), `SK` = /home/agent2/devel/skelly
(its `packages/skelly-assets` submodule is pinned at v0.15.0), `A2` = /home/agent2/devel/arpg2.

## 1. Where the composer lives

Two copies of one algorithm, kept side by side by hand:
- Reference: `SA/tools/actorCompose.mjs` (257 lines; its header says "twin"). It imports `SA/site/clipFrames.mjs`
  (238 lines: clip keys, easing, slerp, `sampleClip`, `decodeFrame`) and mobgen TS: `core/pose.ts` (FK and
  `blendPose`, 295), `core/math.ts` (207), `core/joints.ts` (58), `mob/attack.ts` `blendArmBase` and `eulerToMat3`
  (`:310`, `:268`), `mob/gait.ts` `groundOffset`, `smoothMinAll`, `corners` (`:52`, `:167`, `:1000`). Only those few
  functions are needed; the rest of mobgen (gait.ts 1186 lines, generators) is bake-time and stays out.
- skelly runtime twin: `SK/packages/engine/src/core/actorClips.ts` (439) and `actorPose.ts` (656), which does the
  per-actor orchestration (`posedActor` `:615`, `humanoidPose` `:408`, `standingLocomotion` `:372`, `walkFrame`
  `:395`, `leaperPose` `:512`, `acidPose` `:530`). These carry the game inputs (gait phase, speed, idle time, stance
  weight, attack and flinch times, head yaw).
- Dependencies: none external. Pure arithmetic over plain objects, no three.js, no math lib. (The viewer and
  skelly's renderer use three.js, but only for drawing.)

Input data (built, per mob, in `SA/built/<pack>/actors/`):
- `<mob>.body.json`: bones (id, parent, head, tail, joint frame and limits, voxel centres, hull), `extents` (foot
  corners for ground fit), `groundContactBones`, `bodyPlan`, `lookAt`, `anchors`, regions and boxes. 130-200 KB for
  the big ones, mostly voxel lists the composer never reads.
- `<mob>.clips.json`: clip sets `standing`, `crawling`, `limping`, `dragging` holding clips of four kinds (counts
  over all 92 mobs): `pose` 257 (keyframed quaternion frames), `overlay` 260 (angle frames over a base),
  `motion` 134 (idle: a base frame plus sine oscillators), `jointDelta` 24 (acid only). 100-175 KB for the big ones.
- Mesh GLB (static, no skin). Each vertex's bone index is baked into `TEXCOORD_1.x` in `body.bones` order
  (A2 `.work/decisions/D-G4XU6S3BA2JLXMKA*`). Posed rigidly per bone: skelly packs a 3x4 matrix per bone, one
  texture row per actor, one InstancedMesh per variant (`SK/packages/presentation/src/render/crowd.ts:14-60`,
  `mobActors.ts:776-890`). No skinning weights, no IK.

Output per actor: world transform (3x3 `r` plus `t`, rest to posed) per bone, in `body.bones` order, plus a yaw and
position. That is the whole contract. Hit regions and attachment sites (`posedMouth`, `actorRegions.ts`) are
points transformed by the same bone transforms.

Mobs: 92 total. humanoid 74 (18 bones; the shambler, the zombie kind), acid 6 (29-33 bones, jointDelta), insect 2
(27), dragon 2 (32), critter 2 (21), floater 2, leaper 1 (17, own clip logic), quadruped 1, walker 1,
fused-mass 1 (amalgam.1, 73 bones, flinch only).

The player "doll" is a separate pipeline (`SA/tools/dollRig.mjs`, `locomotion.mjs`, `motions/doll.*.json` in
skelly.body). Not part of this port; ask separately if player bodies are wanted.

## 2. Mechanism versus content

Content (load as is, JSON parsed by the core; no Jsonnet at runtime, `built/` is already JSON): body, clips,
genome, GLB. The built JSON is the contract, so no build-time conversion is needed. A build-time trim of the
voxel lists would cut load size but is optional.

Mechanism to port (about 900 JS lines, est. 1000-1300 Rust):
- Clip sampling: `clipKeys` with `keyPhases`, three easings, loop wrap, `slerp` (`clipFrames.mjs`); quaternion to
  matrix; `blendPose` (mat to quat, slerp, back).
- FK `boneTransforms` (`pose.ts:147`) and the scratch-buffer variant (`:203`) which is what the hot path uses.
- Idle: `applyMotion` oscillators, right-multiplied in content order; stance base blend (`actorClips.ts:201`).
- Locomotion: `walkCursor`, `walkToIdle` (`idleBlendSpeed`), `groundOffset` with smooth-min (`standingFit`),
  `groundFit` over hulls (crawling).
- `applyOverlay` (with `blendArmBase`, `eulerToMat3`), `applyHeadYaw` (needs joint frame, limits, `jointAngles` via
  atan2/asin, `clampJointAngles`).
- `applyJointDelta` (acid only, with `footSoleHold`), leaper's action blend, fused-mass flinch, severed-bone
  hiding (`boneTree.ts`).
- Orchestration (`actorPose.ts`): which clip set (standing or crawling, injury sets), which clips layer in which
  order, `gaitPhaseGain` (distance walked to phase), `flinchSideForId` (integer hash), stance weight advance.

Float and determinism notes:
- All JS f64. Transcendentals: sin, cos, acos, asin, atan2, exp, log, plus `Math.sin` of large arguments in
  `phaseFor` (`actorCompose.mjs:203`: `sin(seed*12.9898+salt*78.233)*43758.5453`, then fract). A port in f64 using
  Rust's `f64::sin` (platform libm) differs from V8 by at most an ulp or two; the x43758 amplifies that to ~1e-11
  on the phase, harmless except at a floor boundary (probability ~1e-11 per call). Never f32 in the composer.
- No `Math.random`, no wall clock, no time-based input: time (`idleTime`), gait phase and seed are explicit inputs.
  This fits D-276Z5EFVMZJ73CIW (per-build determinism, floats allowed).
- Order dependence to keep: oscillator list order (matrix products do not commute); `body.extents` iteration order
  feeds `smoothMinAll`'s sum (`gait.ts:57-61`), so use an ordered map or Vec in file order, not a HashMap; the
  JSON key order of clips. Per-bone work in `blendPose` and `sampleClip` is order-independent.
- `phaseFor` seed is `actor.id ?? seed`; mork must pass a stable seed (handle index, not generation) or idles will
  differ between server and client. Decide this in the port.
- The core's "no libm" rule (D-276) is for worldgen only; the composer may use libm. Server and client are one
  Rust build per platform, so poses agree per build.

## 3. Conformance fixtures

Generator: headless Node, no browser. `node` v26 runs the `.mjs` and mobgen `.ts` directly (type stripping).
Evidence: `SA/tools` `node --test test/actorRig.test.mjs` ran green here (72 tests, 72 s, includes jsonnet install),
and my own script imported `actorCompose.mjs`, `pose.ts` and `gait.ts` with plain `node` and no setup.
Existing harness to reuse or copy:
- `A2/tools/actorFixture.mjs` (75 lines) writes `A2/tests/fixtures/actor/{bogling.body.json,
  bogling.clips.json,expected.json}` (176 KB) and `A2/tests/tactorclips.nim` checks them. arpg2's Nim port
  (`A2/src/actorclips.nim`, 288 lines) covers only pose clips, `applyMotion` and FK. Overlays, jointDelta,
  head yaw, ground fit and orchestration were never ported, so they have no fixture yet. Copy its shape, not its scope.
- skelly's own tests: `SK/packages/deadvox/test/poseAgreement.test.ts`, `actorClips.test.ts`,
  `actorPoseTrace.test.ts`; `SA/tools/test/actors.test.mjs` (1543 lines) and `actorRig.test.mjs`. These assert
  within JS only; none emits a cross-language golden file.

Proposed fixtures (one generator, `tools/` in mork, reading a skelly-assets checkout pinned by tag, per D-RU4G
consequence). Each case: input record plus expected `bones[i].r` (9) and `.t` (3) plus root:
- Layer 1 (pose, motion, FK): per mob in a chosen set, 3-4 clips x 6-8 cursors (on a key, between, loop seam,
  past end, negative) and idle times. About 100 cases for the spike mobs.
- Layer 2 (orchestrated pose): `posedActor` inputs for the humanoid: speed {0, 0.3, 1, 3}, gait phase samples,
  idle time, stance weight {0, 0.5, 1}, attack time samples, flinch time, head yaw, crawling and standing.
  About 300 cases per body plan. Generated by calling `SK` engine's `posedActor` where possible (the engine twin is
  the runtime truth, and `actorCompose.mjs` is the asset truth; the generator should assert the two agree first).
- A few acid, leaper and fused-mass cases when those are ported.
- Size: well under 1 MB if bodies are trimmed to bones, extents and hulls (drop voxel lists), 2-5 MB if not.
- Tolerance: f64 port, absolute 1e-9 on matrix entries and metres (observed differences should be ~1e-15, with
  transcendental noise up to ~1e-12; a loose 1e-9 still catches every logic error). Do not fixture at f32 tolerance:
  the palette is converted to f32 only at the view, and a separate check compares that to f64 within 1e-6.

## 4. Cost, and what the 300-actor spike needs

CPU per actor, measured (scratchpad micro-benchmark, node v26, shambler humanoid, 18 bones): walk sample, ground
offset, idle motion, `walkToIdle`, an attack overlay on one in three, FK: **16.5 us per actor** through the generic
Map and object-allocating path. 300 actors = about 5 ms of one JS thread. skelly itself uses the scratch-buffer
FK (`mobActors.ts:1887`, `:2431`) and pose-texture partial uploads (`poseTextureUpdates.ts`, 113 lines) to cut cost.
skelly keeps no per-actor figure in docs (`bench:shambler-budget` needs an install that is absent here). A Rust
port with arrays, no allocation, should land near 1-3 us per actor (estimate, not measured), so 300 actors is under
1 ms, and tiering (D-JVZKFAZKHJMQBQBJ: reduced rates far out) can cut it further. The criterion records compose
time on turd1 anyway.

Needed for the spike beyond the composer:
- Core: parse body and clips JSON (a JSON dependency in the core, or a compact converter at build time), parse the
  static GLB (positions, normals, vertex colour, `TEXCOORD_1.x` bone index) into neutral vertex data
  (D-WAITJHUJJGGWCIPM: no GPU formats in core), an actor pose table (fixed capacity, handle keyed), and a palette
  view: per actor `bones x 12 f32` in `body.bones` order, borrowed until the next pump.
- Client (C, sokol): one instanced draw per variant; palette in an RGBA32F texture, one row per actor (3 texels per
  bone, as skelly's `crowd.ts`), bone matrix fetched in the vertex shader by `gl_InstanceIndex` and the vertex's
  bone id. This also meets the D-RU4G consequence (a 73-bone body broke arpg2's 64-entry uniform array). Needs
  float-texture vertex fetch on turd1's backend, and the shader toolchain chosen by D-25NNWIRHCCKJBMSL.
- Assets: loading the pack JSON and GLB from a skelly-assets release archive or checkout; the harness must name
  mobs by skelly id (arpg2's rule), not path.

## 5. Sizing

Smallest port that runs the spike: **humanoid, standing set, `shambler` and a few other humanoids as variants**:
walk pose clip + stance idle (motion) + `walkToIdle` + standing ground fit + overlay attack/flinch on a fraction
of actors (so the measurement includes layering) + head yaw. Skip crawling, acid, leaper, fused-mass, severing,
injury sets. Humanoid is 74 of 92 mobs, so the data path is already general.

Steps (one focused agent run each, as the other spikes):
1. Fixture generator + Rust Layer 1: JSON parse, quaternion and matrix math, `sampleClip`, `applyMotion`, FK;
   fixtures green. Largely a port of arpg2's 288 lines plus a generator. 1 step.
2. Humanoid orchestration: `walkToIdle`, `groundOffset` and smooth-min, `applyOverlay` + `blendArmBase`, head yaw
   (joint limits), stance weight; Layer 2 fixtures from the SK engine twin. 1-1.5 steps (the first fixture
   generator that calls the SK engine twin needs its workspace installed; SK `node_modules` here lacks
   `@marcbachmann/cel-js`, so the engine path may need `npm ci` or a copy of `actorPose.ts`'s composition).
3. Core API: pose table, palette view, GLB mesh view, C test. 1 step.
4. Client: sokol instanced render with palette texture, shader, variants. 1-2 steps (the least known; no prior
   sokol instanced-texture code in mork yet).
5. Spike harness on turd1: 300 actors, frame time and compose time recorded, decision and learning written. 0.5-1 step.

Total about **4.5-6.5 steps** for the spike. Later, to the full composer: crawling set and `groundFit` (0.5), acid
`applyJointDelta` (1), leaper (1), fused-mass and severing (1), injury sets and `gaitPhaseGain` (0.5), plus the
fixtures for each: about 4 more steps. Keep these out of the spike.

## Risks

- Fixture sources disagree: asset truth (`actorCompose.mjs`) versus the runtime twin (`actorPose.ts`) can drift,
  and the SK submodule is v0.15.0 while SA is v0.16.0. Pin one tag, and have the generator assert both agree.
- Silent divergence in order-dependent sums and oscillator order (see section 2); fixtures must include
  multi-oscillator idles and two-foot ground fit.
- Float-texture vertex fetch and RGBA32F upload cost on turd1's backend (Iris Xe class); 300 rows x 54 texels x 16 B
  is only about 260 KB per full upload, so cheap, but unverified.
- The built JSON carries voxel lists the composer ignores; parse cost per load is not measured.
- Upstream churn: the rigged GLB path (decision 0025 in `SA/docs/decisions`) is a cheaper alternative for distant
  crowds (glTF animations baked at fixed side, speed and idle overlay); it is not a replacement because the server
  needs live poses for hits and attachments.

## To ask first

- Owner: is the spike limited to humanoids (recommended), or must it show a mixed crowd including an acid or
  leaper kind? That moves the estimate by 1-2 steps.
- Owner: scale. Skelly bodies are 1.7 m at `scale` 1 with 0.05 voxels; confirm mork keeps skelly's units (metres)
  and the +z-facing, `yawOf` convention (`actorPose.ts:358`).
- Upstream (B-EOIMEYAWW4IC7RWF): composer conformance fixtures from skelly-assets itself would remove the
  generator, and the JSON Schema and opaque vertex alpha asks stand. Add one concrete ask: a body file variant without
  voxel lists for composer-only consumers, and a stated stable seed contract for `phaseFor`.
- Ask nobody about the `B-EOIMEYAWW4IC7RWF` body bounds or walk speed to start: not needed for the humanoid spike
  (walk speed comes from the clip's `strideMetres` and `idleBlendSpeed`).
