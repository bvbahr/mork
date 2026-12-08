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
In also: step 7's typed per-kind content map, approved on the avatar-inline sheet after sol-6 review, including schema
and asset-resolution validation and removal of the hardcoded production map.
Out: PLAN.md's Out list; playback layers and visual acceptance.

## Context & constraints
- The lookup of a kind's model is the core's (`core/src/actors/manifest.rs#Manifest::resolve`), and the asset tool
  calls it at fetch: one way to find a model, read from the release's own manifest.
- Step 7 uses typed Local figures content per the owner's avatar-inline approval. Before any authoritative server
  posing consumes selection, it must become peer-shared and covered by the full digest (D-BRIC).
- Tasks 1 and 2 merge together, so main never holds a loader nothing calls; step 1 merges alone.


## Next
Integrate CI-green typed clip content, then harvest the existing pronates follow-up and manifest-resolution decision, account for the already-owned startup gap, and finalize this loader task. Playback and closer standing evidence remain separate active tasks.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Step 1 (B-PNP4AKH5PAA6JZVW): `AssetsContent` is the one type for `assets.json`, without `models`; the tool's own
  `AssetContent` is gone. Fetch resolves each kind's model in the manifest as a mob or a doll, pack included
  (`core/src/actors/manifest.rs` tests: found as a mob and as a doll; refused in neither list, an item, in both, in
  another pack than content names, in a pack the assets do not list). `mise run assets` passes on the base set
  locally; `cargo test -p mork-assets`, `-p mork-content`, `-p mork-core --lib manifest` and clippy pass. A kind
  whose model is not found is named with its key (`manifest.rs#a_kind_whose_model_is_not_found_is_named_with_its_key`).
- Criterion 2 at load: `capi/tests/c_api.rs#a_kind_whose_model_cannot_be_drawn_fails_at_load_naming_the_kind_and_the_model`:
  the client's content measure refuses a kind whose model is in neither list, in another pack than content names, or
  in a pack the assets do not list, naming the kind and the model; and, until task 2, a kind drawn as a doll.
- Steps 2 and 3: `mork-assets unpack` places the pinned manifest beside the packs, trimmed to the lists the core
  reads and in them to the pinned packs' entries, in the same shape (`manifest::trim`): 72,671 bytes against the
  release's 4,553,374. The stamp names the layout and the pinned digests, so a folder laid out before is unpacked
  again (`tools/assets/src/unpack.rs` test; `manifest.rs#the_placed_manifest_keeps_the_pinned_packs_entries_of_the_lists_read`).
  The core resolves every kind's files from it (`Manifest::mob_files`, `doll_files`; `capi/src/actors.rs#kind_files`);
  `KindFiles::in_pack` was removed; the initial `MobFiles` alias subsequently became the mob/doll `KindFiles` variant. `core/tests/manifest.rs`: the shipped kinds resolve to
  files present in their pack; `skelly.body/player` resolves to its rig, five parts and three motions files, all
  present. A path leaving its pack is refused. The pin and `content/shared/assets.libsonnet` list `skelly.body`
  (digest a03bed24…, as GitHub's release lists it and the tool verified on download), so the world's announcement
  lists both packs (`announcement.rs` test). c_api's actor content tests pass.
- Worlds: `skelly.body` in the packs changes the structural content identity, so after the joint merge a world made
  before it, the demo's among them, is refused by a client of the new content (and the other way round).
- Step 4, the doll reference: one exists, headless. skelly-assets `site/kinematics.mjs#boneTransforms` poses the doll
  from `motions/doll.rig.json` by the contract mork's `pose.rs#forward_kinematics` already keeps (a root translation
  and one rotation per bone about its head in rest-world axes, parents first; a bone's node rotation is not read), and
  `site/clipFrames.mjs#sampleClip` samples the doll's clips as the mob's. Its `quatToMat3` divides by |q|², mork's
  `quat_to_mat` takes unit quaternions: a doll fixture's tolerance allows for that. skelly's
  `packages/presentation/src/render/playerFigure.ts` is three.js-bound, a cross-check only. So D-BRIC's fixture line
  holds for dolls.
- Steps 5 and 6, and the motions reader (`core/src/actors/doll.rs`, `core/tests/doll.rs`): `Doll::load` reads the rig
  into the mob body's shape (`rig::Body`, its bones resolved by the mob's `rig::resolve_bone`) plus each bone's bind
  (model, node, site, mirror, rest seat, turn, extent; task 2 keeps the model, node, mirror, rest seat and extent, the
  site read at the eye alone) and `pronates`, the eye, and only the clips a `RoleMap` names,
  resolved by the mob's `resolve_stance`/`resolve_pose_clip`. The player doll loads: 50 bones, every bind a player
  part, four gaits with their pace, stride and period (checked as the mob's walk is), the eye at the bust's eye
  anchors' midpoint [0, 0.87, 0.102] on `head`, and at [0, 1.7079, 0.102] in the idle's base frame (the reference
  FK's figure, within the criterion's 1 mm). Each fault is an error naming its file, and a clip's the role that
  asked: another rig revision (`RIG_REVISION` 15), more than `MAX_BONES` bones, a bind to a model the manifest's doll
  lacks, a bind to a site of another model or none, no head bone, a head that is not the bust's, a bust without eye
  anchors, a motions file of another rig, a clip the motions lack or motions the rig has none of, a map with no gait
  or a name not `motions/clip`, a gait without its speed, stride or cycles or not a loop, an idle naming a pose clip,
  a pose role naming a stance. 12 tests pass. Every actors file is read by `actors/files.rs`, its path in the error.
- Step 8, the cases that do not hang on the role map (task 2's commit, at the review's ask): the fixtures hold
  `dolls.json` (`tools/fixtures/dolls.mjs`), each doll a shipped kind is drawn as, found through the placed manifest
  and posed from the release's own files by `site/kinematics.mjs#boneTransforms`: the rig at rest, each stance
  (`doll_locomotion/idle`) at five times and seeds with its oscillators (`tools/actorCompose.mjs#applyMotion`), the eye
  at rest, placed by `tools/dollRig.mjs#restMeshes` as the bust's site places it, and standing in the stance's base.
  `core/tests/actor_conformance.rs#doll_cases_match` loads each doll through `Manifest::doll_files` and matches all
  eight within 1e-11 (worst 1.1e-16; the standing eye 1.7079 m exactly). So the fixtures read the unpacked release:
  `scripts/test.sh` unpacks before it makes them, and their key covers `assets/skelly-release.json`.
- Footprint: the player doll with the test's map (idle, four gaits, airborne held, two melee strikes) places
  879,488 bytes (`Doll::footprint`); a map's own clips change it.
- CI: step 1 (0c78bd7) green in run 47985990623 (its linux job rerun after the 15-minute job limit cut its
  pinned-assets step); steps 1-6 (c01a6b4) green in run 47991353378; the review's changes (1b4a65b) green in run 47995135773.
- Perf: the manifest is read twice per client start, by the content measure and by the load
  (`capi/src/actors.rs#kind_files`, from `content_footprint` and `load_content`). The release's 4.55 MB took about
  50 ms a parse (opt-level 2, this host); the placed copy, 73 KB, takes about 1.3 ms unoptimized
  (`core/tests/manifest.rs`). The doll loads in about 15-22 ms unoptimized (the rig, the things index and two
  motions files parsed), measured at task 2 against the first-frame budget of 3 s.
- Inline clip-map investigation: Manifest::kind_files embeds RoleMap::interim for all dolls; Doll::read_clips already takes explicit roles, validates rig/clip kinds and gait metadata, and resolves into the arena. core::content::Content provides typed Local loading with validation; no new animation framework is needed. Recommend per-kind typed content, no duplicated asset frames/speed/stride, explicit hold, and a D-BRIC amendment limited to doll selection. Require peer-shared scope before authoritative posed hits; primitive fixtures do not prove orchestration. Owner question answered on mork2 shelf avatar-inline/avatar.ask.json; approval still pending.
- Implemented approved typed FiguresContent in core/src/content/figures.rs, Local and keyed by actor kind; role types have one definition there. Manifest resolution requires complete doll coverage, rejects unknown/non-doll entries and receives explicit roles; production RoleMap::interim removed. Shipped selections live in the body pack; test-pack mobs have no figure entries. Compiler validates the schema/kind keys; asset load validates clip names/kinds/rigs and strictly increasing distinct gait speeds. Unique resolved gaits are bounded by available asset clips, without an arbitrary extra gait cap. Added schema, coverage, duplicate/order/speed, Local identity and C API failure tests. Before the owner's GH-first reminder, local targeted tests passed (figures schema, content identity, doll, manifest, actor-table, C API) and core/capi/content all-target clippy passed. Full fixture and cross-platform validation now belongs to CI.
- CI 48126996103 passed source 763636e: Linux check/test/pinned-assets and Windows cross-build. Inline self-review checked schema ownership, Local identity exclusion, manifest coverage, explicit holds, gait uniqueness/order, no production fallback and unchanged per-frame path. The source change is ready for integration; no independent code-review claim.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: done: the placed manifest trimmed to the pinned packs' lists (4.55 MB to 73 KB; ~50 ms to ~1.3 ms a
  parse, read twice per client start); the doll reads only the motions files and clips its roles name. Not done: the
  doll's load time and footprint against the first-frame budget, and the motions files' parse time per file, which
  task 2 measures when the doll is loaded at start. Gaps: none left open by this task beyond task 2's measurement.
- [ ] backlog: `layers.rs#joint_angles`/`joint_rotation` read every joint flex-twist-abduct; a doll's `pronates`
  bones (the forearms) twist last (site/kinematics.mjs `localRotation`), so limits on a doll need the flag honoured
- [ ] decision: a kind's model is resolved in the pinned release's manifest, as a mob or a doll, pack included; the
  asset tool checks it at fetch with the core's own lookup
- [ ] perf: typed selection validates only at content load; role-map heap is transient and resolved clips remain in the measured arena. Existing actor-table zero-net-load/zero-pump-allocation tests pass. No new measured startup timings claimed; doll-mesh owns startup measurement and B-PYQWHCN7EXOY4HQR already tracks the over-budget cold launch. No new per-frame work in this increment.

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 step 1: one assets type; the release check resolves every kind's model as a mob or a doll
- 2026-12-08 steps 2-3: the manifest placed beside the packs and every kind resolved from it; skelly.body pinned
- 2026-12-08 steps 4-6: the doll reference named; the rig reader, the eye, and the motions reader behind a role map
- 2026-12-08 review: main merged (step 1 merged as f298e7b); the manifest trimmed at unpack; MobFiles, Bind::node,
  a part's name; one file reader, one bone resolver; criterion 2 tested at load; faults and role names in errors
- 2026-12-08 step 8 in part (on task/doll-mesh, at its review): the doll's rest, stance and eye cases against the reference
- 2026-12-08 Doll-clips investigation brief prepared at /home/agent1/scratch/mork/U-M3P4GC6S3AP4HBLA/brief.md in worktree avatar-clips-audit. Opus session f97e0765 hit its weekly limit before work and was stopped; no findings claimed. Retry after reset or owner-approved model substitution.
