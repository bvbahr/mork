# Plan

Each task is a child unit of slice/avatar on a branch of its own, in DESIGN.md section 7's order; the why of each is in DESIGN.md.

## Steps
- [x] 0 datagram: the datagram ceiling from the transport (merged 2fc2d07)
- [x] 1 doll-load: U-M3P4GC6S3AP4HBLA delivered; manifest/rig/eye/clip loading and approved typed content integrated in 3acf095, CI 48126996103 green. Twist-last limits follow-up is B-EPYUG7LLOO2XZHAF; startup gap remains in task 2 and B-PYQWHCN7EXOY4HQR.
- [ ] 2 doll-mesh: the assembler; the player kind's model `'skelly.body/player'`, `eye_height` 1.708 and the box
  height in `content/packs/mork.body.libsonnet`, the eye check at load, the kind's `figures.json` entry in the base
  set. *Done when:* every assembled vertex lies in its bone's shipped `bind.box`; a set 2 cm off the doll's eye fails at
  load and the base set loads; crowd bench and first-frame time measured on rob1; a shot of the standing doll.
- [ ] 3 locomotion: the derived motion (`actors::motion::Motion`) replaces the table's `Locomotion`; gaits, airborne hold, lower-body turn, reverse;
  remotes feed it. *Done when:* two replicas fed the same snapshot stream derive identical states per tick; a scenario
  takes a scripted player through idle, walk, run, jump; shots from a second client.
- [ ] 4 pitch: `pitch` in `MoveInput` and `ActorState`; the pitch layer. *Done when:* another client's doll bends to a
  scripted player's pitch; shots.
- [ ] 5 action: the server's build state, the wire record, the protocol bump, the action layer. *Done when:* a second
  and a third client see break and place on the tick the edit lands, alike; 8-player bandwidth measured; shots.
- [ ] 6 first-person: own row, nullable eye, horizontal anchor, bone collapse, own action at the click, the sweep test.
  *Done when:* the sweep passes; shots ahead, down at the legs, walking, digging, placing.
- [ ] 7 measure: the frame scenario with 8 animated players on rob1 (actors CPU and GPU, own-body fill); perf line; the
  owner judges shots and feel.

Tasks 1 and 2 merge to main together, once the doll is drawn, so main never holds a loader nothing calls; task 1's
first step (B-PNP4AKH5PAA6JZVW) changes nothing drawn and may merge alone.

## Task 1: doll-load

**Goal.** The client's content load finds every kind's model in the pinned manifest, and the core can load the player
doll from the pinned release: its rig, its standing eye and the clips its roles name. Nothing is drawn differently.

**Depends on.** The doll-clips source is settled: typed per-kind content, approved on avatar-inline after sol-6 review.
Implement the validation and scope boundary in DESIGN section 1; independent motion work remains eligible.

**Done when** (each shown by a test named in the test plan, and CI green on the branch: linux and windows):
1. `AssetsContent` is the one type for `assets.json` and has no `models`; fetch checks each kind's model against the
   pinned manifest, pack included; `KindFiles::in_pack` is gone and every kind's files come from the manifest the
   asset tool placed beside the packs.
2. A model name that is neither a mob nor a doll in the manifest, is both, or lies in a pack the assets do not list
   fails at fetch and at load, naming the kind and the model.
3. The pin and `content/shared/assets.libsonnet` list `skelly.body`; `fetch --remote` passes in CI.
4. The pinned doll loads into an arena: 50 bones at the rig revision the reader is written for, its five part models
   found, its standing eye 1.708 ± 0.001 m, each role's clip resolved; the footprint is stated.
5. Each fault is an error at load that names the file and what is wrong: another rig revision; more than `MAX_BONES`
   bones; a bind naming a model the doll's manifest entry lacks; no eye anchors on the bust; a motions file for
   another rig; a role with no clip named; a named clip absent; a gait with no speed or stride.
6. The doll reference is named: doll cases from it pass within the composer's tolerance (1e-11), or the lead holds a
   record that none poses the doll and mork's tests hold its path.

**Scope.**
In: B-PNP4AKH5PAA6JZVW (one assets type, `models` dropped, the release check per kind), widened to dolls; the manifest
placed beside the packs and read at load; `skelly.body` in the pin and the assets; the rig reader, the eye, the motions
reader and clip resolution, in a doll module beside `core/src/actors/rig.rs`; the role-to-clip map at the source the
owner approved (`figures.json`, its type and validation); doll fixtures
if a reference exists.
Out: the assembler and mesh (task 2); the switch of the player kind to the doll, the eye and box heights and the eye
check (task 2); `figures.json`'s other fields and the base set's entry (the tasks that read them); every layer
(tasks 3 to 6).

**Files, by where they change.** `tools/assets/src/{content,main,unpack}.rs` and `tools/assets/tests/pin.rs`;
`core/src/content/assets.rs`; `core/src/actors/{rigs,mod}.rs` and a new doll module; `capi/src/actors.rs#kind_files`;
`assets/skelly-release.json`; `content/shared/assets.libsonnet`; `tools/fixtures/{gen,cases,reference}.mjs` and
`scripts/fixtures.sh` if a reference exists; `core/tests/actor_table.rs` (`KindFiles::flat` stays for fixtures).

**Steps.**
1. B-PNP4AKH5PAA6JZVW as its item says, with the per-kind check reading both manifest lists.
2. The asset tool places the pinned manifest beside the unpacked packs; the core resolves each kind's model in it to a
   mob's or a doll's files; `KindFiles::in_pack` goes. The base set's kinds load as before.
3. Pin `skelly.body` at v0.16.0 and list it in the assets content.
4. Find the reference (DESIGN section 3): `site/kinematics.mjs` and `tools/dollRig.mjs` in skelly-assets, skelly's
   `playerFigure.ts` as cross-check. Record which, or that none; report it for the lead's record.
5. The rig reader: bones (their node rotations are all identity at rig revision 15, so the reader does not read them; `bind.rest` carries the seat), `bind` (model, part node, site, mirror, rest, turn, box), joint limits;
   the rig revision as a named constant of the reader.
6. The eye: the bust's `eye_left`/`eye_right` anchors, their midpoint seated on the head bone at rest.
7. The motions reader: check each file's rig; resolve only the clips the roles name, into the content block, in the mob
   clips' frame shape so `pose::sample_clip` reads them. The role map comes from typed per-kind content, with the
   schema and cross-file invariants in DESIGN section 1 tested before load succeeds.
8. Doll cases in the fixtures if step 4 found a reference: rest forward kinematics, sampled clip frames, the standing
   eye.

**Test plan.** Targeted `cargo test` while developing; the suite on GitHub Actions (`ci.yml` on the branch).
- tools/assets: the release check passes for a mob and for a doll, fails for a name in neither, in both, and in an
  unlisted pack (manifest fixtures in the test, as `content.rs`'s tests do); the placed manifest matches the pinned
  digest (`tests/pin.rs`).
- core, resolution: the base set's kinds resolve through the manifest to the files they loaded from before
  (the c_api settings tests and `core/tests/actor_table.rs` keep passing); a doll name resolves to the doll's rig and
  parts.
- core, doll load, on the pinned `skelly.body`: the counts and the eye of criterion 4.
- core, doll faults: one test per fault of criterion 5, each on the pinned files with one field changed in the test,
  asserting the error names the file and the fault.
- content: `figures.json`'s role map validates; a missing role, an unknown role, and an airborne role that is
  neither a clip name nor `'hold'` each fail with the reason.
- fixtures: the doll cases of step 8 within 1e-11, or none, as step 4 found.
- perf: the content footprint with the doll stated in Evidence; parse time of the manifest and the motions files noted
  (the first-frame budget is measured at task 2).

## Verification
- Criterion 1 (drawn as the doll): task 2's shot and the bind-box test.
- Criterion 2 (states animated, the same on every client): tasks 3 and 5's replica and multi-client tests and shots.
- Criterion 3 (full body in first person, no clipping): task 6's sweep and shots.
- Criterion 4 (eight animated players in budget): task 7 on rob1.
- Criterion 5 (shots judged): the owner, at task 7.
