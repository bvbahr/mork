# Plan

Each step is one commit with its tests, taken in order. The milestone's DESIGN.md holds the why, and its PLAN.md
slice 2 the source of these steps. Each step is measured before the next. Mesh and composer LOD are built either
way, as the milestone's criterion 1 names them; cheaper vertices only while D256 still fails a limit.

Every measured claim is a bare `mise run deploy U-OU57ZJ47QSKW2V25 <run>` on the reference machine, sharing its
serial queue with slice/told, and its figures go in Evidence. D128 and D256 are the milestone's zombie-only workloads
(owner, call 2): 126 and 254 zombie_1, a crowd doll of the player's kind and the bench's own doll.

**Start now:** the announced capacity (no step yet: add one), then step 6; step 5 is not needed while D256 holds; steps 1, 2a, 2b, 3a, 3b and 4 are done and measured (2b's look in motion the owner judged fine; 3b's is the owner's). Calls 1 to 3 are answered (sheet
`drive-calls/2026-12-15-horde-and-backlog.ask.json`), so D128 and D256 are judged as they are measured.

## Steps

**1. The mix, measured.**
- [x] 1a. **A count per kind.** The crowd's content (`world.actors`) gains a count per kind, stood by
  `capi/src/crowd.rs#Crowd` in a deterministic placement; the single-kind and uniform-mix forms stay, so the bogling
  bench is unchanged. Evidence: crowd module tests that each kind's standing count matches its content and that
  standing allocates nothing; the renderer-reported drawn count per kind in the measured runs; the bogling bench's
  draws unchanged.
- [x] 1b. **Night, with carried lights.** The crowd run gains a night visit with a glowstick and a flashlight
  carried in view through the existing frame path's carried lights, and reports each kind's drawn count. Evidence:
  `crowd-d128`, `crowd-d128-night`, `crowd-d256` and `crowd-d256-night`, with `trial-actors` beside them; the
  baseline of every later step.

**2. Mesh LOD.**
- [x] 2a. **Derivation.** This slice's DESIGN.md settles how LOD meshes are derived from the pinned meshes
  (B-H4A3HQP4RZLBSDJG: 2 to 4 times fewer triangles) and the distances, in content. The derivation is deterministic
  and its meshes live in the content block (DESIGN.md, Mesh LOD). Evidence:
  - the tests DESIGN.md's Algorithm names: the search over counts that are not monotonic, tiny and emptied parts kept
    by the fallback, zero-area source triangles and a zero-extent part, mixed-bone faces, differently coloured corners
    mapped to one representative (each surviving corner keeps its own colour, never shared across colours),
    zero-area survivors, nonfinite input refused, and a pinned mesh derived twice with identical vertex and index
    values;
  - measured equal to filled block size;
  - the actual block bytes at freeze, the increment and the total.
- [x] 2b. **Drawing by distance.** The instanced draw picks each actor's LOD by its distance, one draw per occupied
  kind and level. Evidence:
  - a draw test of the level chosen at each distance band;
  - the four crowd-d runs (D128 and D256, day and night), each reporting vertices, triangles, occupied draws, actors
    and upload p99 separately, against DESIGN.md's hypothesis.

  The owner judged the look in motion, moving through and hovering about both thresholds with animated mobs and
  dolls: "looks fine" (sheet 2026-12-16-lead-trial, lod-look), so no hysteresis is needed.

**3. Composer LOD and the pump.**
- [x] 3a. **Cycle cuts** (B-YQYKVBXID4UQALRM). Profile posing in `core/src/actors/` and palette assembly, and cut
  cycles per actor without changing a pose. Evidence: the composer's fixtures still match; `crowd-d256` with
  actors-pump's cycles per actor before and after. Measured: cycles per actor from `actors_pump::counted` on the
  bogling bench (-11.8 %); `crowd-d256` itself gives actors-pump thread CPU timings, not cycles.
- [x] 3b. **Far actors posed less often.** Beyond a content distance, actors are posed every k frames, staggered by
  a stable phase assigned on entering the far population, after an immediate first pose; balanced phase occupancy
  gives an even steady-state share, not a per-frame bound (the first pump poses everybody, and selective departures
  can empty a phase); near actors are posed every frame. Evidence: module tests of the stagger
  (every far actor posed once in every k pumps after the immediate entry pose, while continuously far, an even share while the phases are balanced, the first-pump and
  departure exceptions, the same schedule on the same build) and of the
  fixtures for every posed frame; `crowd-d256`.

**4. The pump's spikes** (B-Y2USTBOURUFGQ3NX), done: bounded on the measured daytime workload, cause unresolved, no fix (STATE's Evidence). The night run and the comparison stay owed to the frame criterion (Verification). Explain or bound the actors-pump spikes at 256 on the code of step 3,
from the existing counters, ruling the open causes in or out. Evidence: `crowd-d256` and `world`'s
`actors_pump::bench`, with the finding recorded; a fix, if one follows, is its own commit with the reruns.

**5. Cheaper vertices, only if D256 still fails.** Packed vertices, yaw in the bone matrices or two texels a bone
(B-H4A3HQP4RZLBSDJG's candidates), each measured alone. Evidence: `crowd-d256` per candidate.

**6. The moved gate, if slice 1 moved it here.** Once both slices have landed, rerun slice 1's D128 server-told frame
on the merged code. Evidence: that run, or the gate recorded as moved on to slice 8 when slice 1 has not landed.

Per-actor culling is built only if the frame scenario or play shows actors off screen costing the share.

## Verification
Frame: step 1b's runs and the last step's `crowd-d256` and `crowd-d256-night`, counts checked as drawn. Pump: step 4.
Comparison: `trial-actors` beside each judged run, unchanged. Moved gate: step 6.
