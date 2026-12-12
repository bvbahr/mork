---
phase: execute
parent: U-UPRHFJO5K7EPJW3G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - 'measured first: the per-pixel walk of a beam through its box, on the reference machine from the night viewpoints, its GPU time per beam with the own beam and with the most beams a test set carries; if walk-all misses the reference machine''s share (D-CBCY4M2MH23FPM7A) the call goes back to the owner with the numbers before the rest is built'
  - 'the cone tests pass: the walk in the box equal to the sim''s; turning in place, moving within a voxel, crossing voxels and chunks, late completion'
  - 'the cone job''s input tests pass: missing chunks and columns, contention with streaming'
  - '`the_flashlight_wielded_is_seen_by_every_client` passes'
  - the GPU never-darker check passes over night shots with the flashlight, own and watched, on near and coarse terrain
  - CI green on both jobs
  - 'perf: the occlusion''s GPU time per beam with the own beam and the most beams a test set carries; the beams'' boxes'' bytes and their upload a frame; the cone''s sim query in `bench`'
---

# task/beam

## Purpose
The flashlight, the slice's second carried light (slice/night criterion 4): a cone light in the core's sim light
model, wielded from the spawn kit's second slot, drawn by every client and never through a wall (the owner's
cone-shadows = walk-all, 2026-12-10).

## Scope
In: PLAN.md task 6. First the measurement of the per-pixel walk on the reference machine; then the cone light in
`core/src/world/light.rs` and `perceived`, the beam's pose and its opacity box built by cone jobs, `LightShape::Cone`
and its refusals, the flashlight in `mork.light-sources` and the spawn kit's second slot, cone lights in
`MorkLightSlots`, the beam drawn in `terrain.c` and `actors_render.c`, walked per pixel through its box.
Out: the night frame run and its budget judgement (task 7); D-ZS43UVPNS5JBWJAV's amendment, which is the lead's from
what this task measures; perception (slice 12).

## Context & constraints
slice/night DESIGN.md part 4 (the model, the pose and box, the cone job's inputs, cone-shadows), Storage and API, Risks
("the per-pixel walk's cost"). The owner's cone-shadows answer is walk-all, its cost measured first: a miss of the
reference machine's share (terrain and its shadows 7 ms, GPU 14 ms at p99) returns the call with the numbers. Measured
runs go through `mise run deploy`; the reference machine's numbers only (D-RU5OXNOXJ2EKDEIZ).

## Next
CI, and the measured run of the actors' pass.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1, the walk measured first (2026-12-11), on the reference machine through `mise run deploy
  U-5DSCAMANDQYKV3QI frame` (AMD VERDE, radeonsi, Mesa 25.0.7; powersave; run lock held; other processes 0.5 to 1.2 %;
  every run valid, exit 0). A probe build, not kept (in the build host's scratch, named after the unit, `-probe.patch`, on
  ec3a48fe): the terrain fragment stage walks `BEAM_PROBE_BEAMS` beams from the camera's eye along its forward, the
  design's cone (30° half angle, 20 m = 40 voxels, level 15 falling to 0), each through an open box of its own (83 a
  side, a bit a voxel, a storage read a voxel visited, an Amanatides-Woo walk capped at 80 steps), each beam's eye a
  hundredth of a voxel from the last so its set-up is not shared. The standing frame run (base set, the standing
  viewpoints that `content/sets/night.jsonnet` uses too, at the budget's 128 m view distance) stood in for task 7's
  night run. Two interleaved rounds, 0, 1 and 7 beams; p99 / mean in ms (logs in the build host's scratch, named
  after the unit, `-runs/<b0|b1|b7>-<r1|r2>`):
  - 0 beams: terrain 4.10-4.16 / 3.40 and 4.10-4.14 / 3.37; GPU 6.78-6.85 / 5.46 and 5.43.
  - 1 beam: terrain 7.42-7.49 / 4.45 and 7.62-7.68 / 4.52; GPU 9.73-9.86 / 6.50 and 9.86-9.98 / 6.58.
  - 7 beams: terrain 31.7-32.0 / 8.47 and 32.3-32.5 / 8.53; GPU 34.8-35.3 / 10.56 and 10.61; frame interval mean 19.5
    ms (frames missed).
  - Per beam that covers much of the view: at least 3.3 to 3.6 ms of terrain p99, about 4 ms each with seven over one
    another. Actors' GPU unchanged (0.69 p99): the probe walks terrain only.
  - How far from the shipped walk: open boxes, so hidden faces walk their full length (dearer); seven beams on the same
    pixels (the worst overlap); no actors' pass, no edge margin, no outward soft edge, a fixed count (cheaper). A
    visible face's walk is the length a real box's would be.
  - Verdict: walk-all misses terrain's 7 ms share with the own beam alone and the GPU's 14 ms with seven. The owner's
    call returns with the numbers: sheet drive-calls/2026-12-11-beam (`dert check` sound), its recommendation checked
    by pi (anthropic/claude-fable-5-2; findings in the build host's scratch, named after the unit, `-sheet-check.txt`, all
    applied to the sheet).
- Core-then-measure, the walk on real boxes (2026-12-11), on the reference machine through `mise run deploy
  U-5DSCAMANDQYKV3QI frame-beam|frame-beam-glow` at efa6b71d42 (AMD VERDE, radeonsi, Mesa 25.0.7; powersave; run lock
  held; 128 m view distance). `frame-beam`: the eyes run's eight seats on `content/sets/beam.jsonnet`, the windowed
  client wielding the flashlight over the roof it builds at beside the seven's glowsticks; `frame-beam-glow`: the same
  with the glowstick, the control. p99 / mean in ms (logs in the build host's scratch, named after the unit,
  `-beam-runs`):
  - Order A B B A B A A B (A beam), all eight valid (exit 0, other processes 0.5 to 1.4 %).
  - beam: terrain 7.49-7.74 / 5.91-5.98; GPU 10.24-10.50. glowstick: terrain 4.80-5.25 / 3.50-3.93; GPU 7.55-8.00.
    Actors 1.65 p99 in both.
  - The beam adds 2.3-2.9 ms at terrain p99 (the open-box probe 3.3-3.6). Verdict: misses the 7 ms share by 0.5 to
    0.75 ms; GPU within its 14.
  - Probes, not kept (diffs and logs in the build host's scratch, named after the unit, `-<probe>.patch` and
    `-<probe>-runs`):
    - block8, coarse blocks of 8 voxels, A B B A, the first beam run void (missed its 'connect-to-near-meshed' gate):
      beam 7.55-7.62 / 6.17 (one run), glowstick 5.06-5.25 / 3.90-3.98; no saving.
    - unwalked, the beam lit with no walk, A B B A, the first beam run void likewise: beam 5.25-5.31 / 4.00 (one run),
      glowstick 4.54-4.67 / 3.40-3.44; the walk is about 2.2-2.4 ms, the light 0.7 ms.
    - range12, the flashlight's range 12 m, a warm-up run not counted then A B B A, all valid: beam 7.49-7.62 /
      5.90-5.92, glowstick 5.12-5.18 / 3.82-3.88; no saving.
    - The glowstick arm ran 4.54-4.67 in the build without the walk and 4.80-5.25 in the three with it (across
      sessions): the walk's code may cost about 0.5 ms a frame with no beam drawn.
  - The owner's call returns with the numbers: sheet drive-calls/2026-12-11-beam-measured (`dert check` sound), its
    options checked by pi (anthropic/claude-fable-5-2) in passes, every finding applied (in the build host's scratch,
    named after the unit, `-measured-check*.out`).
- Criterion 2, the cone tests: `world::cone` (the walk in the box equal to the world's) and the replica's beam tests
  (turning in place, moving within and across voxels, a late box dropped, a third beam waiting) pass.
- Walk-cost probes ready for the reference machine (`task/beam-probes`, 2026-12-12):
  - Selection: `MORK_BEAM_WALK` (`default` or unset, `off`, `lean`), forwarded by `scripts/deploy.sh`, read at shader
    compile time in `client/src/beams.c` (`beams_shader`), printed as `beams: walk=<mode>` in the run log, and
    refused on any unknown value.
  - `off` compiles the walk and beam path out of `TERRAIN_FS` (`#define BEAM_WALK_OFF`, no `Beams` SSBO or `beam_*`
    uniforms referenced).
  - `lean` cuts live values across the loop (`at` and `left` packed in two `uint`s, `sign_of` dropped in favour of
    `per_unit`'s sign, `eye`/`origin` read from uniforms, `normal` dead before the loop, bounds checked once before
    the loop, no dynamic vector indexing) and adds the 2-voxel middle level (each 4-voxel block's 64 bits packed as
    eight 2-voxel sub-block bytes in `OpacityBox`, zero extra words and zero extra storage reads).
  - Local proof on the build host (`MORK_SOFTWARE_RENDER=1`, shots and logs in
    `/scratch/agent1/mork/U-5DSCAMANDQYKV3QI-probes`):
    - `world::cone` (10 tests, including 48,000 randomized candidate points and a 2-voxel sub-block corner tie) passes.
    - Still own-beam shot (`beam` set, `--eyes --hand 1 --ticks 300`, 8435 runs drawn): `default` and `lean` are
      byte-for-byte identical (0 differing pixels of 921,600), while `off` differs by 42,723 pixels (the beam's lit
      terrain).
    - `glow` never-darker check passes under `default`, `off` and `lean` (0 darker, worst 0.000 levels on both
      viewpoints).
    - `frame-players.sh beam` (`default`, `lean`) and `frame-players.sh beam-glow` (`default`, `off`, `lean`) all
      exit 0 with `beams: walk=<mode>` logged; unknown `MORK_BEAM_WALK=bogus` is refused cleanly (exit 1).
- Walk-cost probes on the reference machine (2026-12-12, logs on the build host at /scratch/agent1/mork/U-5DSCAMANDQYKV3QI-probes/deploys, each run's log shows its beams: walk= mode): gpu-terrain p99 / mean in ms. (1) frame-beam-glow, the walk compiled in (default) and out (off), order A B B A B A A B; run 4 (default) was refused before measuring, deploy.sh printed its usage line (cause below): default 4.80-5.31 / 3.52-3.77 (3 runs), off 4.67-5.31 / 3.64-3.87 (4 runs). The walk's code has no detectable additional cost without a beam; the 0.5 ms seen across sessions was between-session noise. (2) frame-beam, default and lean, order A B B A B A A B, all valid: default 6.91-7.30 / 5.28-5.43, lean 5.63-6.59 / 4.38-4.62; whole GPU p99 default 9.73-10.11, lean 8.45-9.34. Lean saves about 0.9 ms of mean and 0.6-1.3 ms at p99 and holds the 7 ms terrain share in every run (0.4 to 1.4 ms under), where default misses it in 3 of 4. Both carry the 2-voxel middle level of ee12ac00; default already ran 0.3-0.6 ms under the first runs' 7.49-7.74.
- The lean walk is the one walk (2026-12-12): `MORK_BEAM_WALK`, the `off` path, the old default walk, the `beams: walk=`
  line and the switch's forwarding in `deploy.sh`, its unset in `measure-test.sh` and `beams` in `frames.sh`'s
  grep are gone; `beams_shader` joins one set of parts. The lean text is the walk unchanged (the 2-voxel middle level
  included), so the reference machine's lean numbers above stand for it; the measured run of the merged build is the
  owner's deploy. Tests, in `core/src/world/cone/tests.rs`: `OpacityBox::cell` (the walk's cell: block, sub-block or
  voxel) is pinned for each of a block's eight sub-blocks and voxels, and fails with the sub-block skip removed;
  `shader_clear`, a statement-for-statement Rust copy of the GLSL walk (the byte-packed position and steps left, the
  box read from the second of three slots, the others solid), equals `OpacityBox::walk` over 48,000 candidate points
  and the tie lines (more than 1000 clear and 1000 blocked), and fails with its tie rule flipped. The walk's whole
  text, helpers included, is extracted from `beams.h` and compared line by line, in order, with a copy held beside
  `shader_clear`; each shader-only mutation failed that test: the `p_left` repack shift `<< 8` to `<< 9`, `cell = 2` to
  `cell = 4`, one repeated `beam_advance` dropped. The declarations before the walk (`beam_bit`, `BEAM_WORDS`,
  `BEAM_COARSE_AT`, the other constants and uniforms) are pinned the same way, as C lines naming the Rust constants
  the copy uses; shader-only `at >> 5` to `at >> 4` and `BEAM_COARSE_AT`'s value changed to the box's words each
  failed it. No GL context runs in the suite, so the copy
  does not prove the GPU's arithmetic (division not correctly rounded, fused operations): the frame runs and the
  software-rendered shot (identical to the default walk's pixel for pixel) stand for that. On the build host `mise
  run check` passes (34 s of 60) and the suite passes (172 s of 151, unmeasured, load above 25); with the walk the
  only one, `MORK_SOFTWARE_RENDER=1 scripts/frame-players.sh beam` exits 0 (its first try timed out at load 31 before
  the near view was meshed, the second passed) and `scripts/glow.sh glow` shows 0 darker, worst 0.000 levels.
- The one-walk build measured on the reference machine (2026-12-12, `frame-beam` of 7e176865, four runs, logs in the
  build host's scratch under `U-5DSCAMANDQYKV3QI-onewalk2/`): gpu-terrain p99 / mean in µs, run 1 6400..6463 / 4526,
  run 2 5824..5887 / 4468, run 3 6528..6591 / 4606, run 4 6336..6399 / 4428. All four hold the 7 ms share (0.4 to 1.2
  ms under), as the lean probe's did; the commits since change only test code, scripts and STATE.
- Deploy run 4's refusal, cause suspected, not shown for that run (its log holds the usage line, not the pipe's
  statuses). `deploy.sh` checked the name with `printf | grep -qx` under `pipefail`. Reproduced under load with the
  real binary (`command grep`, no function in the script, the old pipe form, PIPESTATUS recorded): 1 to 7 nonzero pipes
  in 3000 in 8 of 8 parallel loops, every one statuses `141 0`, printf killed by SIGPIPE after grep quit at its first
  match (an earlier loop with a bare `grep` that was no function there gave 1 to 2 in 3000 in 5 of 8). So the hazard
  needs no wrapper. L-XWVFCA7F3VPDMFXR's exported `grep` function wrapper is a second possible cause, not
  reproduced here: this tool's shell defines `grep` as a function but does not export it (`declare -f`, not `-fx`),
  and whether the shell that launched run 4 exported it is unknown. Fixed in `deploy.sh` and the same shape in `lint-c.sh` with `command grep` on
  a here-string, fixed-string (`-qxF`, `-qF`), none left in 24,000 for the here-string form.
- The box's sizes in C have one source (2026-12-12): `MORK_BEAM_BOX_WORDS`, `MORK_BEAM_VOXEL_WORDS` and the other
  `MORK_BEAM_*` are consts of `capi/src/beams.rs`, which cbindgen exports to the header `beams.h` includes, and
  const asserts there tie each to the core's `BEAM_*`; no C macro repeats a value. Planted
  `MORK_BEAM_VOXEL_WORDS = 18523`: `cargo check -p mork-capi` failed (E0080, `MORK_BEAM_VOXEL_WORDS as usize ==
  BEAM_VOXEL_WORDS`), reverted.
- The flashlight in the base set (2026-12-12), as DESIGN part 4 and the plan's task 6 have it: `mork.light-sources`
  (`content/packs/mork.light-sources.libsonnet`, a cone of 30 degrees and 20 m, level 15, `#fff1d8`) joins the deadvox
  pack's list and its spawn kit's second slot, behind the glowstick that stays wielded first. The measurement set
  `content/sets/beam.jsonnet`, which added the flashlight to `frame-eyes`, is gone: `frame-players.sh beam` and
  `beam-glow` run on `frame-eyes` itself, as base now holds it. The owner's earlier call that it was no item of the base
  set's until its cost was judged (core-then-measure, 2026-12-11) is met by the four one-walk runs above, all under the
  7 ms terrain share. The base kit keeps its 4 slots (the game's choice); the test set's kit (glowstick, candle,
  flashlight, one empty slot) has 4 too, and `block`'s kit-slot test makes its larger kit from the test set's items
  itself rather than reading the base set's.
- Criterion 4, `the_flashlight_wielded_is_seen_by_every_client` (2026-12-12), in `server/tests/night.rs`, a phase of
  `every_client_sees_a_change_of_hand` rather than a test of its own (AGENTS.md, Adding a test: that test already holds
  the two clients, so `servers.txt` gains no line; both now hold the world, the carrier's too). The carrier takes the
  test set's kit slot 2 (a flashlight, added to `mork.test`, whose kit has 4 slots, the last one empty) into its
  hand: the watcher and the carrier each read through `mork_core_beams` one beam, the carrier's actor, with its level,
  colour, half angle cosine and range of the item, its eye in the eye's voxel, its look equal to `Beam::new`'s, its
  box's origin centred on that voxel and its words held; none before it (a point light) and none after (an empty
  hand). It fails with the look turned by 900 yaw steps in `LitActor::of` (planted, reverted).
- The never-darker check over beams (2026-12-12): `Replica::check_light` builds each published beam's box afresh
  (`light_beams`, the chunks and tops held, never the box the picture read) and walks it to every sample, `judge`
  taking the brighter of the beam's level and the sim's (`MorkLightCheck::beamed` counts the pixels a beam lights
  above the rest), on terrain sides and, with the actors' pass below, inside an actor's voxels. The oracle first walked to the point on the
  side's plane, from the beam's side, and 4 of 887k pixels failed at 9 levels: back faces of the beam, which the
  sim's walk lit and the shader (nudging 1/256 voxel along the face's normal, toward the eye) does not; the oracle now
  nudges the same way (`in_front_of_sides`). `scripts/glow.sh glow-beam` (set `glow-beam`, the flashlight in the
  watched player's hand by night; bundle-run.sh run of that name) under `MORK_SOFTWARE_RENDER=1`: 0 darker over both
  viewpoints (81717 and 49722 beamed pixels), and with the terrain shader's beam light halved (planted, reverted) all
  beamed pixels fail (worst 6.5 levels). Unit test `a_pixel_a_beam_lights_is_judged_against_the_walk_found_afresh`.
  Not covered: the client's own flashlight and coarse terrain (the backlog item below makes it fail there).
- The actors' pass (2026-12-12), `client/src/actors_render.c`: `lit` takes `beam_light` at the fragment's own point
  (no side, so no nudge), through the same `beams_shader` walk and boxes as the terrain, bound as the terrain binds
  them (`actors_render_draw` and `actors_scene_draw` gain the beams); the check's oracle judges actor pixels against
  the beam's level at their point. `glow-beam` seats a second, idle player (`frames_seats`) beside the flashlight's
  carrier: 0 darker, and with the actors' beam light halved (planted, reverted) 117 and 29 pixels fail (worst 6.5
  levels). Unit test, an actor's surface beside the side, in `a_pixel_a_beam_lights_is_judged_against_the_walk_found_afresh`.
  Seen in a software shot, not measured: the actors' pass costs a walk a fragment of an actor's body, not yet timed on
  the reference machine.
- Criterion 3, the cone job's inputs (2026-12-12), in `core/src/replica.rs`: `a_cone_job_waits_for_a_chunk_on_its_way_
  and_the_tops_of_a_followed_column_and_leaves_out_the_rest` (no chunk wanted and no column followed: nothing given,
  job asked; a chunk on its way or a followed column whose tops are unknown: unasked; a chunk refused: left out; a chunk
  held: its slot), failing with either wait removed (checked each, reverted). The chunk slots' reserve:
  `CONE_SLOT_RESERVE` (`MAX_CONE_JOBS_OUT` × 343 = 686) comes on top of `MorkSessionSpec::slots()`, so the footprint
  grows by 686 chunk slots (2.8 MB of payload bytes at one byte a voxel, 4096 a slot, and their headers), and the client
  content's `spare_slots` and resident chunks are bounded by what is left of `MAX_SLOTS`. `a_chunk_let_go_under_a_cone_
  job_keeps_its_slot_from_the_reserve_not_streamings`: with a cone job out and its chunk let go, the slot is retired, not
  free, and streaming still has `resident_chunks + spare_slots` free; it fails with the reserve 0.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] learning: on the reference machine a per-pixel voxel walk of a flashlight's cone (20 m, one storage read a voxel)
  costs terrain about 3.3 to 3.6 ms at p99 for one beam covering much of the view and about 4 ms a beam with seven:
  three times the spike's shadow pass for the whole view, so a plain per-pixel walk does not fit beside terrain.
- [ ] learning: on real boxes with a coarse level a bit a 4-voxel block the walk still costs terrain 2.2 to 2.4 ms at
  p99 for the own beam on the reference machine, and neither blocks of 8 nor a 12 m range save any of it: the steps
  beside surfaces, not open air or length, are the cost; the beam's light without the walk costs about 0.7 ms.
- [ ] perf: done, the walk's GPU cost per beam on the reference machine on the probe and on real boxes, and the boxes'
  bytes in the session block (75,264 a buffer aligned, two a light slot; the cone jobs' headers `MAX_CONE_JOBS_OUT` ×
  26 aligned blocks); not done,
  the upload a frame, the cone's sim query in `bench`, the shipped occlusion with several beams, wait on the owner's
  answer.
- [ ] backlog: the actors' pass's GPU time on the reference machine (frame-players beam runs, measured), and a shot
  showing an actor lit by the beam, not just the check's count.
- [ ] backlog: the never-darker check over beams on coarse terrain and for the client's own flashlight (shots of both).
- [ ] backlog: the beam on coarse terrain: the walk ends at a coarse quad's own point, which may lie inside or behind
  fine opaque voxels, so it shadows where the sim lights; it wants `mesh_coarse`'s rule as `carried_light` follows it
  (code review, 2026-12-11).
- [ ] backlog: the GLSL walk against the sim's beyond equal times: it compares with `<` and `==` where `Walk::earlier`
  uses `total_cmp` (NaN and signed zero differ), GLSL's division is not bound to round correctly and a GPU may fuse
  what the copy in `cone/tests.rs` does not, and a point on an inner edge is nudged along its normal only, where
  `carried_light` nudges both ways; the copy settles equal times in `f32`, a GPU shot against the sim's lit voxels
  would settle the rest.
- [ ] learning: a `printf | grep -q` under `pipefail` fails when grep exits at its first match while printf is still
  writing, so a check that is true can answer false on a loaded host; test a list with a here-string.
- [ ] backlog: a `LitActor`'s beam is not checked as its other fields are (level, range against
  `MAX_CONE_RANGE_VOXELS`, a finite eye and look, the eye voxel equal to `eye`), though the box's size and the walk
  staying in its box rest on them.
- [ ] backlog: tests not yet written: a beam's eye crossing a chunk face (the kept pose in the old frame), put away
  and wielded again while a job is out, slot reuse with a cone job out, `mork_core_beams` and `MorkBeam`'s layout in
  `capi/tests/c_api.rs`.
- [ ] backlog: cleanups from the review: one slot mirror for `beams.c` and `carried.c`; the two-way dependency between
  them (`carried_upload` uploads beams, the beams' GLSL uses `carried_tint` and `carried_eye`); `BeamLights` keeping
  whole `MorkBeam`s with pointers past the pump; the third stringify pair; cone jobs folded into the light jobs'
  counters and time; a box for a beam put away counted as orphaned; DESIGN part 4 behind the code (84 a side and
  75,248 bytes, `shape: { cone }`, the pose in the tables, no versions in the job's inputs).

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 walk-all measured on the reference machine (frame run, 0/1/7 beams, two rounds): one beam terrain p99 7.42-7.68 ms of 7, seven beams GPU p99 34.8-35.3 of 14; misses, gated awaiting owner (drive-calls/2026-12-11-beam)
- 2026-12-11 owner (sheet beam, beam-walk): core-then-measure
- 2026-12-11 the cone light in the core (`world::cone`): the model, `LightShape::Cone` and its refusals, the opacity box with a coarse level a bit a 4-voxel block, its walk crossing a clear block in one move, tested equal to the world's walk
- 2026-12-11 the beam in the replica (`replica::beams`): its pose told with the frame, its box built by cone jobs (two out at most, two buffers a light slot) around the eye's voxel and published with it; tested turning in place, moving within and across voxels, a late box dropped, a third beam waiting
- 2026-12-11 the beam drawn: `mork_core_beams` (pose and box a slot, boxes new with the light slots' changes), the client's mirror of the boxes (`client/src/beams.c`) and the terrain's walk through them, ported from `OpacityBox::walk`; the measurement's set (`content/sets/beam.jsonnet`, the flashlight in the kit's second slot, not base's) and runs (`frame-beam`, `frame-beam-glow`)
- 2026-12-11 the walk on real boxes measured on the reference machine (eight runs counterbalanced; probes of 8-voxel blocks, of no walk and of a 12 m range): beam terrain p99 7.49-7.74 ms of 7, glowstick 4.80-5.25; misses by 0.5-0.75 ms, gated awaiting owner (drive-calls/2026-12-11-beam-measured)
- 2026-12-11 code review (pi, anthropic/claude-fable-5-2): a box built for a voxel the eye has gone back out of is dropped, tested; the walk's reciprocal `precise`; the rest to Harvest
- 2026-12-11 main merged in (fog-soften, sector-cull, pump-worst, no-display-refused, review-40-fixes): the terrain draw binds the beams' uniforms and draws the sector cull's runs; the window build keeps `beams` beside the headless `camera_view`; `frame-beam` and `frame-beam-glow` join main's drawn runs, evidence included
- 2026-12-11 merged to main (branch CI 48872131371 on task/beam-sync; check and the suite at the merge, 93 s of 151); held for the owner's call on drive-calls/2026-12-11-beam-measured
- 2026-12-12 owner (2026-12-12, beam-measured sheet): How do we close the beam's last 0.5 to 0.75 ms? = find-the-cost: one bounded round of probes on the walk, then decide; the walk keeps one way of drawing every beam, equal to the sim's, and no beam is drawn through a wall
- 2026-12-12 opacity box (`world::cone`): packed each 4-voxel block's 64 bits as eight 2-voxel sub-block bytes (zero extra words, zero extra storage reads) and added the 2-voxel middle level to `OpacityBox::walk`, tested equal to the sim's walk across 4-voxel, 2-voxel and 1-voxel steps
- 2026-12-12 walk probes (`MORK_BEAM_WALK=default|off|lean`): added `off` (walk and beam path compiled out of `TERRAIN_FS`) and `lean` (fewer live values, no dynamic indexing, 2-voxel middle level), forwarded by `scripts/deploy.sh`; proved `default` == `lean` pixel-for-pixel on a still beam shot and `glow` never-darker check passing on all three variants
- 2026-12-12 walk probes measured on the reference machine: lean holds the 7 ms terrain share in every run, the walk's code has no detectable additional cost without a beam; owner: lean is the one walk
- 2026-12-12 the lean walk is the one walk: the `MORK_BEAM_WALK` switch, the `off` path and the old walk removed; the walk's cell (`OpacityBox::cell`) tested, the GLSL walk pinned by a Rust copy equal to `OpacityBox::walk`
