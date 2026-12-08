---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - slice/avatar PLAN.md task 1's done-when criteria 1-6 hold, each shown by its named test
  - CI green on the branch
---

# task/doll-load

## Purpose
The core loads the player doll from the pinned release, and every kind's model resolves through the pinned manifest; nothing drawn changes

## Scope
In: slice/avatar PLAN.md "Task 1: doll-load", its In list: B-PNP4AKH5PAA6JZVW widened to dolls (step 1, which may merge
alone); the manifest placed beside the packs and every kind resolved from it; `skelly.body` pinned; the doll reference
named; the rig reader, the eye, the motions reader and clip resolution behind a role map the caller hands in.
Out: PLAN.md's Out list; the role map's source (step 7's map, pending the owner's doll-clips answer).

## Context & constraints
- The lookup of a kind's model is the core's (`core/src/actors/manifest.rs#Manifest::resolve`), and the asset tool
  calls it at fetch: one way to find a model, read from the release's own manifest.
- Steps 1 to 6 do not wait on doll-clips; step 7's map source does (A: `figures.json`, B: a table in code).
- Tasks 1 and 2 merge together, so main never holds a loader nothing calls; step 1 merges alone.


## Next
Steps 1 to 6 committed, with the motions reader and clip resolution behind `RoleMap`; step 7's map source waits on
the owner's doll-clips answer, then step 8.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 1 (B-PNP4AKH5PAA6JZVW): `AssetsContent` is the one type for `assets.json`, without `models`; the tool's own
  `AssetContent` is gone. Fetch resolves each kind's model in the manifest as a mob or a doll, pack included
  (`core/src/actors/manifest.rs` tests: found as a mob and as a doll; refused in neither list, an item, in both, in
  another pack than content names, in a pack the assets do not list). `mise run assets` passes on the base set
  locally; `cargo test -p mork-assets`, `-p mork-content`, `-p mork-core --lib manifest` and clippy pass.
- Steps 2 and 3: `mork-assets unpack` places the pinned manifest beside the packs, in the stamp
  (`tools/assets/src/unpack.rs` test: the placed copy has the pinned digest; another manifest unpacks again). The core
  resolves every kind's files from it (`Manifest::mob_files`, `doll_files`; `capi/src/actors.rs#kind_files`);
  `KindFiles::in_pack` is gone. `core/tests/manifest.rs`: the shipped kinds resolve to exactly the paths the old layout
  built; `skelly.body/player` resolves to its rig, five parts and three motions files, all present. A path leaving its
  pack is refused. The pin and `content/shared/assets.libsonnet` list `skelly.body` (digest a03bed24…, as GitHub's
  release lists it and the tool verified on download), so the world's announcement lists both packs
  (`announcement.rs` test). c_api's actor content tests pass.
- Step 4, the doll reference: one exists, headless. skelly-assets `site/kinematics.mjs#boneTransforms` poses the doll
  from `motions/doll.rig.json` by the contract mork's `pose.rs#forward_kinematics` already keeps (a root translation
  and one rotation per bone about its head in rest-world axes, parents first; a bone's node rotation is not read), and
  `site/clipFrames.mjs#sampleClip` samples the doll's clips as the mob's. Its `quatToMat3` divides by |q|², mork's
  `quat_to_mat` takes unit quaternions: a doll fixture's tolerance allows for that. skelly's
  `packages/presentation/src/render/playerFigure.ts` is three.js-bound, a cross-check only. So D-BRIC's fixture line
  holds for dolls.
- Steps 5 and 6, and the motions reader (`core/src/actors/doll.rs`, `core/tests/doll.rs`): `Doll::load` reads the rig
  into the mob body's shape (`rig::Body`) plus each bone's bind and `pronates`, the eye, and only the clips a `RoleMap`
  names, resolved by the mob's `resolve_stance`/`resolve_pose_clip`. The player doll loads: 50 bones, every bind a
  player part, four gaits with their pace, the eye at the bust's eye anchors' midpoint [0, 0.87, 0.102] on `head`, and
  at [0, 1.7079, 0.102] in the idle's base frame (the reference FK's figure). Each fault is an error naming its file:
  another rig revision (`RIG_REVISION` 15), more than `MAX_BONES` bones, a bind to a model the manifest's doll lacks,
  a bust without eye anchors, a motions file of another rig, a clip the motions lack or motions the rig has none of,
  a map with no gait or a name not `motions/clip`, a gait without its speed or stride or not a loop, a stance where a
  pose clip is wanted. 9 tests pass.
- Footprint: the player doll with the test's map (idle, four gaits, airborne held, two melee strikes) places
  879,104 bytes (`Doll::footprint`); a map's own clips change it.
- Perf: the doll loads in about 15-22 ms unoptimized here (the rig, the things index and two motions files parsed).
- CI: step 1 (0c78bd7) green in run 47985990623 (its linux job rerun after the 15-minute job limit cut its
  pinned-assets step); steps 1-6 (c01a6b4) green in run 47991353378.
- Perf: the placed manifest is 4.55 MB and parses in about 50 ms (`core/tests/manifest.rs`, opt-level 2, this host),
  once per content load, on the client's first-frame path (budget 3 s, measured at task 2).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: the manifest (4.55 MB, ~50 ms) is parsed on every content load; a manifest trimmed to the pinned
  packs at unpack would cut it
- [ ] backlog: `layers.rs#joint_angles`/`joint_rotation` read every joint flex-twist-abduct; a doll's `pronates`
  bones (the forearms) twist last (site/kinematics.mjs `localRotation`), so limits on a doll need the flag honoured
- [ ] decision: a kind's model is resolved in the pinned release's manifest, as a mob or a doll, pack included; the
  asset tool checks it at fetch with the core's own lookup

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 step 1: one assets type; the release check resolves every kind's model as a mob or a doll
- 2026-12-08 steps 2-3: the manifest placed beside the packs and every kind resolved from it; skelly.body pinned
- 2026-12-08 steps 4-6: the doll reference named; the rig reader, the eye, and the motions reader behind a role map
