# Plan

Each step is one commit with its tests, taken in order. The milestone's DESIGN.md holds the why, and its PLAN.md
slice 2 the source of these steps. Each step is measured before the next. Mesh and composer LOD are built either
way, as the milestone's criterion 1 names them; cheaper vertices only while D256 still fails a limit.

Every measured claim is a bare `mise run deploy U-OU57ZJ47QSKW2V25 <run>` on the reference machine, sharing its
serial queue with slice/told, and its figures go in Evidence. D128 and D256 are the milestone's workloads: 94 and 190
zombie_1, 32 and 64 gorehorn, a crowd doll of the player's kind and the bench's own doll.

**Start now:** step 1a. Every step builds and measures on the owner's defaults; calls 1 to 3 gate only the judging
of D128 and D256 (sheet `drive-calls/2026-12-15-horde-and-backlog.ask.json`).

## Steps

**1. The mix, measured.**
- [ ] 1a. **A count per kind.** The crowd's content (`world.actors`) gains a count per kind, stood by
  `capi/src/crowd.rs#Crowd` in a deterministic placement; the single-kind and uniform-mix forms stay, so the bogling
  bench is unchanged. Evidence: crowd module tests that each kind's drawn count matches its content and that standing
  allocates nothing; the bogling bench's draws unchanged.
- [ ] 1b. **Night, with carried lights.** The crowd run gains a night visit with a glowstick and a flashlight
  carried in view through the existing frame path's carried lights, and reports each kind's drawn count. Evidence:
  `crowd` at D128 and D256, by day and at night, with `trial-actors` beside it; the baseline of every later step.

**2. Mesh LOD.**
- [ ] 2a. **Derivation.** This slice's DESIGN.md settles how LOD meshes are derived from the pinned meshes
  (B-H4A3HQP4RZLBSDJG: 2 to 4 times fewer triangles) and the distances, in content. The derivation is deterministic
  and its meshes live in the content block. Evidence: a test that the derivation of a pinned mesh is identical run
  to run, and their footprint at freeze.
- [ ] 2b. **Drawing by distance.** The instanced draw picks each actor's LOD by its distance, one draw per kind and
  level. Evidence: a draw test of the level chosen at each distance band; `crowd` at D128 and D256, day and night.
  The owner judges the look in play.

**3. Composer LOD and the pump.**
- [ ] 3a. **Cycle cuts** (B-YQYKVBXID4UQALRM). Profile posing in `core/src/actors/` and palette assembly, and cut
  cycles per actor without changing a pose. Evidence: the composer's fixtures still match; `crowd` at D256 with
  actors-pump's cycles per actor before and after.
- [ ] 3b. **Far actors posed less often.** Beyond a content distance, actors are posed every k frames, staggered by
  id so each frame poses an even share; near actors are posed every frame. Evidence: module tests of the stagger
  (every far actor posed once in k frames, an even share a frame, the same schedule on the same build) and of the
  fixtures for every posed frame; `crowd` at D256.

**4. The pump's spikes** (B-Y2USTBOURUFGQ3NX). Explain or bound the actors-pump spikes at 256 on the code of step 3,
from the existing counters, ruling the open causes in or out. Evidence: `crowd` at 256 and `world`'s
`actors_pump::bench`, with the finding recorded; a fix, if one follows, is its own commit with the reruns.

**5. Cheaper vertices, only if D256 still fails.** Packed vertices, yaw in the bone matrices or two texels a bone
(B-H4A3HQP4RZLBSDJG's candidates), each measured alone. Evidence: `crowd` at D256 per candidate.

**6. The moved gate, if slice 1 moved it here.** Once both slices have landed, rerun slice 1's D128 server-told frame
on the merged code. Evidence: that run, or the gate recorded as moved on to slice 8 when slice 1 has not landed.

Per-actor culling is built only if the frame scenario or play shows actors off screen costing the share.

## Verification
Frame: step 1b's runs and the last step's `crowd` at D256, by day and at night, counts checked as drawn. Pump: step 4.
Comparison: `trial-actors` beside each judged run, unchanged. Moved gate: step 6.
