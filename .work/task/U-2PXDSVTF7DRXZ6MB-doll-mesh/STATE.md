---
phase: finalize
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
(core/src/actors/manifest.rs#KindFiles, core/src/actors/rigs.rs#Figure), the doll standing in its idle (core/src/actors/compose.rs#Doll::compose);
the eye check at load (core/src/actors/doll.rs#Doll::validate_eye_height, EYE_SLACK_METRES); the player kind's model
`skelly.body/player` and eye_height 1.708 (content/packs/mork.body.libsonnet); task doll-load's C API doll stub and its
test case removed.
Out: the doll's layers (tasks 3 to 6); the dolls.json entry and the role map's source (doll-load step 7).
The owner chose to keep the 1.8 m box and accept ceiling clipping.

## Context & constraints
- One place builds a kind's files from content and the manifest: core/src/actors/manifest.rs#Manifest::kind_files,
  which the C API and the tests call.
- The role map is the kind's dolls content (core/src/content/dolls.rs#RoleMap), approved on the avatar-inline sheet;
  it names the owner's DESIGN section 1 interims until skelly-assets 497 and 498 ship.
- A doll takes the C API's motion call; the attack, flinch and head-yaw calls are ignored on a doll at the call
  (core/src/actors/table.rs#Table::start_attack, #Table::start_flinch, #Table::set_head_yaw): its action and pitch
  come from the server's state.
  The calls' docs say so, in the header too (capi/src/ffi.rs); they are the crowd bench's, and leave the public header
  once the server drives mobs (B-TMKXP2T44GQ4IJ27).
- The conformance fixtures hold the mobs the client draws, now bogling and gorehorn; the synthetic mob is still made
  from the shambler, which is built for it alone (tools/fixtures/gen.mjs, SYNTHETIC_FROM). A kind drawn as a doll is
  told from a mob by the placed manifest, as the core tells it (tools/fixtures/reference.mjs, DOLLS), and has its own
  cases (tools/fixtures/dolls.mjs, doll-load step 8), so the fixtures are made after the assets are unpacked.
- The structural content identity changed with task 1's pack list (`skelly.body`); this task moves only the full
  digest, through the player's model and eye height. No saved-world test needed a change.

## Next
Owner answered standing-close = changes; diagnosed (Evidence, standing-close): the doll is as designed for
D-IBHNQ4KHH6FS5FEP's 0.5 m voxel and stands on its floor in play; the close-up floated it. The owner kept the 0.5 m
block and raised the doors (B-VWSFZWE4EIOCVC45). The stale actor placements behind side.png are fixed on
task/doll-proportions, merged with origin/main b249ba19; the Fable review's fixes are in and CI is green on the
merged tip (Evidence). Next: the lead's merge; the owner may judge the grounded shots by eye (Evidence's shelf).
Eight-player animated proof remains slice task 7, not this 300-actor stress run.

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

- The crowd's 5.6 ms baseline (D-BRIC4XEFD4VCJ7SO, 300 posed humanoids, 733k triangles, triangle-bound) is not
  comparable to a crowd with dolls: a doll is 14,914 triangles against a shipped mob's 2,060 (bogling) or 2,814
  (gorehorn), so a uniform 300 of the three kinds is about 1.98M triangles, some 2.7 times the baseline's. The bench
  at this commit is a new baseline, not a regression check.
- Review (Fable): the mob calls' doll behaviour stated in their docs; one word, node, for a thing's mesh node
  (`glb::ThingNode`, `Thing::node`, the assembler's errors); `Bind` keeps only what is read (`site` and `turn` gone;
  `mirror` held against the rest scale's determinant in the assembler; `extent` test-only, kept because the bind-box
  test needs it from content); every fault of a part's GLB and of a bind the assembler cannot seat is an error naming
  its file and fault (core/tests/doll.rs#a_part_glb_at_fault_is_refused_naming_its_file_and_fault, 11 faults, and
  #a_bind_the_assembler_cannot_seat_is_refused_naming_the_rig_and_fault, 3; a non-finite scale has no JSON spelling,
  so a zero scale stands for it); a doll drops an attack and a flinch and never turns its head, its palette moving by
  the idle alone, as its untold twin's (core/tests/actor_table.rs#a_doll_ignores_a_mobs_attack_flinch_and_head_yaw);
  the eye error reaches the C API's `why`
  (capi/tests/c_api.rs#a_kind_whose_eye_is_off_its_dolls_fails_at_load_naming_both_heights); the doll's rest, stance
  and eye match the reference (doll-load step 8's role-map-independent cases,
  core/tests/actor_conformance.rs#doll_cases_match). Local: clippy clean; core lib 208, doll 17, actor_table 9,
  conformance 5, manifest 2, c_api 17 (serial) pass.
- CI green at 9e19cd2: CI run 47999413352 (roobie/mork, before the move) (linux: check, test, pinned assets; windows).
- CI green at f2a58f7 (the review's changes): CI run 48004072205 (roobie/mork, before the move).
- rob1 crowd 300/600 via flock -x /home/agent1/scratch/mork/rob1.lock mise run deploy, 2026-12-08: exit 0, complete stamp, Radeon VERDE on :0, powersave, outside CPU 3.1% (below 7%). Provenance f3efc743b3-bded071c (uncommitted docs only). Actors-pump wall p50 808-815 us/p99 2784-2815 us; GPU actors p50 23040-23295 us/p99 23552-23728 us. Stress baseline, NOT eight-player proof or comparable to the old mob-only crowd. First frame 5162.183 ms exceeds 3 s, launch-to-init 4421.236 ms; content footprint 44.291 ms/load 11.152 ms, content block 2658688 bytes. Cold-start gap remains B-PYQWHCN7EXOY4HQR. Logs/stamp/viewpoint shots shelved at avatar/doll-mesh-2026-12-08; no owner visual acceptance claimed.
- Added doll-close content overlay and deploy/bundle run for isolated close/side assembly shots. Reuses existing crowd spawn/renderer with one seeded player doll and explicitly labels scripted idle-pose movement; changes only local camera/window/render settings and actor count, not shared content. No on-host tests run for this increment; GitHub Actions validates it before rob1 visual capture.
- Closer evidence captured from source 1eff1bd after GitHub CI 48130432720 passed (Linux/Windows). Deploy build succeeded but SSH localhost failed with permission denied; direct rob1 capture under the exclusive lock then produced isolated close/side PNGs using the same binaries. Visual evidence only: scripted idle pose above terrain, not grounded gameplay, gait proof or a valid deploy measurement. New owner sheet: /home/agent1/.local/state/dert/shelf/-home-agent1-devel-mork2/avatar-inline/standing-close.ask.json. Original avatar-inline sheet applied: clip source implemented and closer evidence delivered.
- Standing-close, the size: the rig's bind boxes over the idle's base root (0.8379 m) stand the doll from its soles at
  0 m to its crown at 1.828 m (3.66 voxels of 0.5 m), its eye at 1.708 m (3.42 voxels), hands 0.76 m across; the box
  is 1.8 m by 0.6 m (3.6 by 1.2 voxels), its step 0.6 m, its jump's peak 1.33 m. A 1.8 m person 3.6 blocks tall is
  D-IBHNQ4KHH6FS5FEP's scale (skelly's block), not an error; a Minecraft-like reading (1.8 blocks) would need a 1 m
  voxel, the owner's call. Generated doors are 3 voxels (1.5 m), lower than the box (core/src/world/worldgen.rs).
- Standing-close, the floating: doll-close spawns the crowd at the visit centre chunk's corner, y 8 m, ungrounded;
  the terrain about the origin tops at -25.5 m (an overhang at -15 m), and what the shot showed behind the doll lay 30
  to 60 m off, so far blocks looked small beside a doll 7 m from the camera. The camera (fov 50, 7 m) distorts
  nothing; the shot lacked near terrain. In play a remote doll is placed at the server's position, its feet.
- The drawn doll stands on its floor, as tall as its box: a watcher's posed mesh of the standing walker, placed as the
  actor shader places it, within 1 cm of the floor's top and 5 cm of 1.8 m
  (server/tests/doll.rs#a_watcher_draws_the_standing_walkers_doll_on_its_floor_as_tall_as_its_box).
- Grounded shot: scripts/doll-grounded.sh (content/sets/doll-grounded.jsonnet) has a headless player join first and
  land on a level pad of the shipped seed, voxel column (-29, -48), terraces one and two voxels up along -x; the
  windowed client draws it from eye height (1.708 m) 4 and 5 m off, in CI's Scenarios step. One `frames_set` runs the
  server and both clients on the set (scripts/frames.sh). A crowd of none allocates room for one
  (client/src/crowd.c#crowd_alloc): a portability fix, as C lets calloc(0) answer NULL and qsort and bsearch want
  valid pointers; glibc answers non-NULL, so nothing failed.
- CI green at 3b633af (origin/main be76cba merged): https://github.com/roobie/mork/actions/runs/48178522078; its shots
  fetched with scripts/ci-shots.sh. corner.png: the doll's feet on the grass of the pad, the one- and two-voxel steps
  behind it. side.png drew the doll 2.8 m from where it stands: a client defect. The visit left the session on the
  frame it turned playable, which is the frame the camera's path starts, so the actors were never pumped again and
  every later viewpoint drew the first viewpoint's eye-relative placements (an offset of (-2.8, -0.8, -2.8) m, the
  corner's eye to the side's). doll-close's side.png showed no doll for the same reason.
- The fix, as merged with origin/main 1ce1e1f (whose played client brought the same `stays` to the visit,
  client/src/visit.h#Visit): the windowed client keeps the session while it draws actors and its camera flies the path,
  beside play and a measured window, when viewpoint shots are asked for, as shown() waits for them; a run without
  them, play.sh's shot among them, ends its visit as before (client/src/window_main.c#stays_for_path,
  `app.visit.stays`). Every frames_run
  fails on a viewpoint shot after the session ended, as pitch.sh already did, through frames_gates' last gate
  (scripts/frames.sh#frames_held); window-smoke, with no actors, still shoots its viewpoints after the session, so
  terrain culling without one stays tested. scripts/stamp-test.sh proves the gate: an evidence run whose every
  viewpoint was shot held passes, and the same log with no viewpoint shot, or with one shot after the session
  ended, fails saying so (each failing case passes with the gate taken out, checked locally). The watched player joins through the one headless-join helper pitch.sh's
  players now use too (scripts/env.sh#player_join).
- scripts/ui-screen.sh starts its server through server_start (same log, guard, set `skewed`, one session, data
  folder from server_data, its EXIT trap through stop_on_exit): equivalent by reading only; ui-screen is in neither
  the suite nor CI's Scenarios, so its first run is the next deploy of ui-screen.
- CI green at dc7defe (origin/main b249ba19 merged, with the review's fixes):
  https://github.com/bvbahr/mork/actions/runs/48258859386 (linux: check, test, pinned assets, scenarios; windows);
  before it, 48255628790 at 5a9d052. Every frames_run there passed frames_held, so each viewpoint was shot with its
  session held. Its doll shots are shelved at /home/agent1/.local/state/dert/shelf/-home-agent1-devel-mork/doll-mesh/
  (dert http://192.168.9.73:8765/_/s/5es4d6oip7): doll-grounded-viewpoints/corner.png and side.png both draw the
  doll where it stands, its soles on the pad's grass, its crown well over the one- and two-voxel terraces behind it;
  side.png no longer draws it 2.8 m off. doll-close-viewpoints/side.png draws the doll (it drew none before);
  pitch-viewpoints show the three pitched dolls as on main.

## Harvest
- [x] backlog: idle sliding is already owned by task/locomotion U-HHY4JEQIQJ7DFSUV; no duplicate backlog item.
- [x] learning: no new durable record needed for seating/mirroring: assemble.rs documents why and the bind-box/fault tests hold the contract. D-L5Z covers the assembler choice; copying the algorithm into prose would drift.
- [x] learning: no new durable record needed for fixture-kind discovery: the generator and conformance tests carry it, with D-BRIC/L-FGWD documenting the reference rationale. Synthetic mob fixture coverage remains separate.
- [x] perf: arena footprint and no-pump-allocation proof plus the valid rob1 stress baseline are in Evidence. The stress run is not eight-player proof; slice step 7 owns that gap. Cold launch and remaining parse attribution are performance backlog B-PYQWHCN7EXOY4HQR. Closer-shot timing is not judged or used to clear either gap.
- [x] backlog: generated doors (3 voxels, 1.5 m) are lower than the 1.8 m box; the owner raised them, B-VWSFZWE4EIOCVC45
  (already recorded; nothing new to add).
- [x] backlog: edit B-CIRWSNYZCCMJIJB7's third Notes bullet: replace "and task/doll-proportions' watched idle player
  meet the watcher half of the second bullet once they merge" with "and task/doll-mesh's scripts/doll-grounded.sh
  (frames.sh's `frames_watched=1`: a headless player joins first, idle) meet the watcher half of the second bullet",
  and append "Once the scripted walker gives grounded gait evidence, scripts/doll-close.sh and its set retire: the
  crowd's floating doll is assembly evidence only."
- [x] perf: the windowed client holds its session until its path is flown only when it draws actors and viewpoint
  shots are asked for (stays_for_path); play.sh's shot asks for none and is unchanged. The client of a frames run
  always ran until the path was flown (shown(), as frames_shoot always asks for viewpoint shots), and a ticks run's
  figures are printed at exit over every frame, so the figures cover the same frames as before; no measurement
  window got longer. What changes is only the frames after the ticks were heard and before the path ends: they now
  carry the session's work (terrain uploads, the actors' pump) where before they drew a world left behind. On the
  defaults nothing changes: 600 ticks at 30 Hz are 20 s, the base path 13.5 s; it changes only when fewer ticks than
  the path are asked. Window runs (crowd.sh, frame-unsynced on a trial set) read their measured window, which
  measure_holds already held: unchanged. So measurement windows need no bound of their own: the window runs have one,
  and a ticks run was never bounded by its ticks.
- [x] backlog: layout-aware bundle preparation recorded as B-YJRF3UB7MTJKWC56. Localhost SSH authentication is a host prerequisite for further formal deploy measurements, not a code fallback to add.

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 the doll assembled into the content block and drawn as the player kind, its eye checked at load
- 2026-12-08 CI green at 9e19cd2
- 2026-12-08 review (Fable, approved with changes): the doll's dropped calls documented, node for the mesh node, fault
  tests, the doll cases of doll-load step 8, the bench held for the lead
- 2026-12-08 CI green at f2a58f7
- 2026-12-08 box-height hold gone (owner: keep 1.8 m, accept the clip); only the rob1 bench remains held
- 2026-12-08 owner answered standing-close-assembly (mork2 shelf, 20:20Z) = changes: "hard to see, but it seems like its proportions are wrong wrt the terrain?"; the shot showed the doll above the terrain, not grounded (a voxel is 0.5 m, so a 1.8 m doll is about 3.6 voxels); hold lifted
- 2026-12-08 deploy to localhost restored (owner's standing key); formal rob1 runs go through mise run deploy again
- 2026-12-08 standing-close: a test holds the drawn doll's soles on the floor it stands on and its height to the box (server/tests/doll.rs)
- 2026-12-08 standing-close diagnosed: scale as designed, the close-up floated; the grounded shot (scripts/doll-grounded.sh) on CI, over task/ci-shots
- 2026-12-08 CI green at 3b633af; the grounded shots fetched
- 2026-12-08 review (Fable): side.png was the client drawing actors from a session it had left; the windowed client keeps the session until its path is flown; one frames_set; one EXIT trap owner (stop_on_exit)
- 2026-12-08 owner, drive-calls/2026-12-09-doll-scale: block-scale = keep-half-metre (D-IBHNQ4KHH6FS5FEP stands; the close-up misled), door-height = raise-doors (B-VWSFZWE4EIOCVC45)
- 2026-12-09 merged origin/main 1ce1e1f; stays_for_path beside play's stays, frames_held a gate of every frames_run, one player_join; CI green at 5a9d052, side.png shots right
- 2026-12-09 review (Fable, fix then merge): the hold only for viewpoint shots (play.sh's shot unchanged), stamp-test proves frames_held, Harvest reworded; merged origin/main b249ba19; CI green at dc7defe, shots shelved under doll-mesh/
- 2026-12-09 harvested: B-CIRW's third note edited; the Harvest heading, lost in an earlier edit, restored. perf: frames after the heard ticks now carry session work only on runs that shoot viewpoints; no measurement window moved. The owner's eye on the grounded doll's height goes on the doll-height sheet
- 2026-12-09 phase execute → finalize
