---
phase: execute
parent: U-LZQRHTQUBT7L3MAF
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - slice/avatar PLAN.md step 2's done-when criteria hold, each shown by a test or shot named in Evidence
  - task/doll-load's C API doll stub and its test case are gone
  - CI green on the branch
---

# task/doll-mesh

## Purpose
The player is drawn as skelly's doll: the core assembles its mesh, and the player kind's model, eye height and eye check follow the doll

## Scope
In: slice/avatar PLAN.md step 2. The things' GLB reader (core/src/actors/glb.rs#Thing) and the assembler
(core/src/actors/assemble.rs#assemble) into the content block; a kind is a mob or a doll
(core/src/actors/rigs.rs#KindFiles, #Figure), the doll standing in its idle (core/src/actors/compose.rs#Doll::compose);
the eye check at load (core/src/actors/doll.rs#Doll::check_eye, EYE_SLACK_METRES); the player kind's model
`skelly.body/player` and eye_height 1.708 (content/packs/mork.body.libsonnet); task doll-load's C API doll stub and its
test case removed.
Out: the doll's layers (tasks 3 to 6); box height (held, 1.8 kept); the figures.json entry and the role map's source
(doll-load step 7); rob1 measurements (the owner's).

## Context & constraints
- One place builds a kind's files from content and the manifest: core/src/actors/manifest.rs#Manifest::kind_files,
  which the C API and the tests call.
- The role map is the interim core/src/actors/doll.rs#RoleMap::interim, the owner's DESIGN section 1 interims, in that
  one place until doll-load step 7 replaces it.
- A doll takes the C API's mob calls: locomotion moves it; an attack, a flinch and a head yaw are let go at the pump
  (core/src/actors/table.rs#Actor::advance) until its layers come.
- The conformance fixtures hold the mobs the client draws, now bogling and gorehorn; the synthetic mob is still made
  from the shambler, which is built for it alone (tools/fixtures/gen.mjs, SYNTHETIC_FROM). A kind drawn as a doll is
  left out of the fixtures (tools/fixtures/reference.mjs, by the checkout's models/dolls).
- The structural identity changes with the player's model and eye height; no saved-world test needed a change.

## Next
- The lead's review.
- Held for the owner: box height stays 1.8 (1.85 is the open ask); the role map's source and the figures.json entry
  (doll-load step 7 replaces RoleMap::interim); the rob1 measurements, by these commands on rob1:
  `flock -x /home/agent1/scratch/mork/rob1.lock mise run build && flock -x /home/agent1/scratch/mork/rob1.lock scripts/crowd.sh 300 600`
  (the crowd bench) and `flock -x /home/agent1/scratch/mork/rob1.lock mise run frame` (the first frame).

## Evidence
- Every assembled vertex lies in its bone's shipped bind box, worst within 1e-5 m, and no triangle faces against its
  normals (mirrored copies' windings reversed): core/tests/doll.rs#every_assembled_vertex_lies_in_its_bones_shipped_bind_box,
  29,828 vertices, 14,914 triangles.
- A kind 2 cm off the doll's standing eye (1.7079 m) fails at load, either way, naming the kind, both heights and the
  slack; 0.9 cm off loads: core/tests/doll.rs#a_kind_whose_eye_is_two_centimetres_off_the_dolls_fails_at_load.
- The shipped set loads, the player as the doll within the slack of its eye: core/tests/doll.rs#the_shipped_set_loads;
  every shipped kind resolves: core/tests/manifest.rs#the_shipped_kinds_resolve_to_their_files_in_their_pack.
- The table drives the doll beside the mobs: its palette is the composer's in f32, a pump allocates nothing, a load
  leaves the heap as it found it, and a doll lets a mob's attack and flinch go: core/tests/actor_table.rs.
- The stub and its case are gone: capi/src/actors.rs#kind_files, capi/tests/c_api.rs (`cargo test -p mork-capi --test
  c_api -- --test-threads=1`, 16 passed; nextest runs each in its own process).
- Shot: `MORK_SOFTWARE_RENDER=1 scripts/crowd.sh 30 300` under Xvfb at the branch's commit, viewpoint `near`: the
  dolls stand among the bogling and gorehorn, kept at /home/agent1/scratch/mork/U-2PXDSVTF7DRXZ6MB/crowd-near.png.

- CI green at 9e19cd2: https://github.com/roobie/mork/actions/runs/47999413352 (linux: check, test, pinned assets; windows).

## Harvest
- [ ] backlog: a walking doll slides in its idle until the gait layer (task 3); the crowd shows it.
- [ ] learning: a thing GLB's part is its node's `extras.part`; it is seated by the bind's rest on the bone's head,
  without the node's own translation, and a mirrored copy's rest scale is negative, so its winding reverses.
- [ ] learning: the conformance fixtures follow the content's kinds, so a kind's model change moves them; the synthetic
  mob's source is now built on its own.
- [ ] perf: the shipped kinds take 2,660,672 bytes of the content block (the player doll's rig and clips 879,488; its
  mesh about 1.49 MB, 29,828 vertices of 44 bytes and 44,742 indices), measured in 37 ms on the debug build; palette rows
  grow from the mobs' 18 bones (216 floats) to the doll's 50 (600); the crowd's software run pumped 30 actors at p50 102 us (not a measurement:
  rob1's runs are the owner's).

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 the doll assembled into the content block and drawn as the player kind, its eye checked at load
- 2026-12-08 CI green at 9e19cd2
