# Plan: bring the lit horde's actor draw under 4.0 ms (task/lit-draw)

Read-only study; nothing was built or run. Paths are from the repo's top.

## The figures

The judged share is `gpu-actors.p99 + gpu-upload.p99`, upper bucket bounds (`tools/harness/src/trial/logs.rs:355`).

| ms | lit | near |
|---|---|---|
| gpu-actors p99 | 4.764 | 3.423 |
| gpu-upload p99 | 0.189 | 0.185 |
| **Share** | **4.953** | **3.608** (reruns to 3.62) |
| gpu-actors mean | 4.566 | 3.396 |

- "p50 4.77" is the same sum at p50 (4.607 + 0.163). "4.76" is gpu-actors alone.
- To pass, gpu-actors p99 must be at most about 3.81, so **at least 0.95 ms must go**. Aim for 1.05.
- The near run's three means are all 3.396, so 0.05 ms is a real difference.

## 1. Today

**Draw**
- Actors are drawn before terrain (`client/src/window_main.c:755`), with no depth prepass or shadow pass.
- There is one instanced draw per kind and level (`client/src/actors_render.c:410-441`), with back-face culling and depth LESS_EQUAL.
- Nothing is culled: all 256 actors, 925,078 vertices and 432,838 triangles are submitted.
- Rows follow table slots (`core/src/actors/table.rs:752`). The bench stands its crowd nearest first, front before behind (`capi/src/crowd.rs`, `framed_at`), so it is already roughly front to back. **Sorting should gain little here.**
- Each vertex costs three palette fetches plus a sin and cos.

**Pixel**
- Every pixel pays the carried-light reach tests, several `pow`s and, with a beam listed, a range and cone test (`client/src/beams.h:200`).
- The near run also lists one beam, so its pixels already pay the cone test.
- A lit pixel adds one tint and `beam_clear` (`beams.h:99`): a loop with one or two buffer reads per move, up to three exit times and inner advance loops. A 20 m beam crosses up to 40 voxels, in 4-voxel moves at best.
- The cost per pixel has not been measured.

**Behind the eye**
- The horizontal view is about 102°. The front 80 % stand within 90°; the other 20 % stand in the rear half.
- About 52 zombies are therefore unseen, and by the spawn positions both dolls too. I estimate 20 to 24 % of the vertices.
- Even if all the time were vertex work, culling saves at most about 1.1 ms; 0.5 to 0.8 is likelier. **Culling alone probably falls short.**

## 2. Experiment: one deploy

Make a throwaway commit, never merged. Build all pipelines at init and pick the variant by `gpu_timer_frame() % 6`. Book each result by `GpuTimes.frame`, as results arrive late. Print `actors: variant <k> mean … counted …`; the harness passes `actors: ` lines through. Compare means only, about 270 frames each. Run `crowd-d256-night-near-lit`.

| Variant | Change (actors only) | Tells |
|---|---|---|
| V0 | none | must read about 4.57, else the rig is wrong |
| V1 | `beam_clear` returns true | V0−V1 = the walk |
| V2 | beam count 0 | V1−V2 = cone test and tint; V2−3.40 = the place |
| V3 | skip actors wholly outside the frustum (generous sphere) | V0−V3 = culling |
| V4 | constant colour | V4 = geometry floor; V0−V4 = all shading |
| V5 | V0 after a depth-only pass outside the span | V0−V5 = overdraw |

**Decisions**
- V0−V3 ≥ 1.05: ship culling only.
- (V0−V3) + (V0−V1) ≥ 1.15: ship culling, then the walk skip. The savings overlap little, as unseen actors shade nothing.
- V0−V1 < 0.3: the suspected cause is wrong. Stop and report.
- V4 > 3.6 even less V3's saving: only less geometry helps, which is the owner's call. Stop.
- V0−V5 ≥ 0.4: report it; overdraw within bodies would need a new idea.

## 3. Remedies, ranked

**A. Cull actors outside the view (low risk, likely 0.5 to 0.8 ms).**
- *Picture:* the same, if the bounds are conservative. Actors cast no shadows (D-ZS43UVPNS5JBWJAV), and carried lights belong to slots, not to drawn figures (D-KVS3DS6QHWFJRKUP).
- *Records:* L-GD2FKL5WRNUN7H5R says avoided vertex work matters most on this GPU.
- *Gate:* `framed` wants 256 drawn. Keep `window drawn`, levels and posed as the rows the core gave, and add `actors: window submitted a to b`. Do not loosen the gate.
- *Could slow:* the far framings, which see everyone and gain only the CPU test.

**B. Skip the walk where it is provably clear (medium risk, at most V0−V1).**
- For each actor and beam, the core tests the volume from the beam's eye to the actor's bounds against the published opacity box. If no opaque voxel is touched and all of it is inside the box, every walk there returns true.
- The shader skips on a flat slot mask, above a flat height one voxel over the feet; otherwise ground contact would defeat the test. Everything else walks as now.
- *Picture:* the same by construction.
- *Records:* L-VCKWO74LT757ZCNY warns that per-fragment selection cost 1.8 ms; this selects per actor. L-PVU7ITZVPDPI4CKO shows that regrouping shader arithmetic can cost time, so terrain's source must stay byte-identical.
- *Bias:* the bench stands half a metre above a roof, so it flatters this. Rough ground gains less.

**C. Sort by distance.** Same picture except exact depth ties. Little gain here; it may help play, where slots are unordered. Backlog.

**D. Cheaper vertices** (yaw sin and cos on the CPU, packed formats). Small gain; rounding can move edge pixels, so the owner's call.

**Not proposed**
- Full depth prepass: doubles the vertex work.
- Shorter beam or larger blocks: no saving (L-PHS43FAQOWGSQ7D2).
- Nearer level distances or per-vertex beam light: they change the look, so the owner's call.

## 4. Steps

**1. Experiment.** Run it, record the table in STATE.md's Evidence, and drop the code. This meets criterion 1. Apply the decisions above.

**2. Commit: "Actors outside the view are not submitted".**
- New `client/src/actors_cull.{c,h}`, pure C with no core calls:
  - At init, a centre and radius per kind and bone from the level 0 mesh. Coarser levels reuse its vertices.
  - Per frame, each row's box from its palette and yaw plus a small margin, then `frustum_may_see`.
- `actors_render.c`:
  - Keep the last upload's placements and boxes in arrays allocated at init (D-PSG42SGCEEZ762OS).
  - Every frame, even when no new composition came, write the visible rows' placements, lights and row index compacted per range.
  - The vertex stage reads its palette row from an instance attribute instead of `first_row + gl_InstanceID`.
- `actors_scene.c`, `window_main.c`: call it in `upload_world` with the frame's camera; report the submitted count, and vertices and triangles as submitted.
- `scripts/build.sh`: add the source and its test to the unit lists.
- Keep this out of `actors-pump`, whose worst frame already reached 2.79 of 3 ms.
- Tests (`actors_cull_test.c`): behind; straddling each plane; around the eye; an outstretched limb; collapsed first-person bones; none visible; compaction keeps each row's data together. In `frame_gates.rs`: `framed` still passes with fewer submitted and still fails with fewer drawn.

**3. Deploy the lit run.** If the share is ≤ 3.95, go to step 5. If the saving is under half of V3's, stop and report.

**4. Commit: "A beam's walk is skipped where the core proves it clear"** (only if needed).
- `core/src/world/cone.rs`: the volume test beside `OpacityBox`, over voxel slabs, bounds inflated by 1/16 voxel.
- `core/src/replica/beams.rs` and `capi/src/{state,ffi}.rs`: one call taking rows' bounds and filling a caller-lent array with slot mask and height. Call it after `carried_upload`, so it judges the boxes just uploaded; with no session, the mask is 0.
- `client/src/beams.{c,h}`: the skip enters only the actor stage's source. Watch `ACTOR_FS_CAPACITY` (16384).
- Tests: a property test over random boxes, eyes and bounds that "clear" implies `OpacityBox::walk` is true for every sampled point; cases for a wall, floor contact, a box edge and two beams; no allocation.

**5. Compare images.** Separate runs cannot match, because actors advance by frame time. Use a throwaway in-process check instead: draw the same uploaded frame twice, old path and new, save both world targets with `shot_save_image`, and compare bytes.
- Views: lit near, unlit near, `glow-beam`, `glow-beam-own`, and one with a zombie half behind a wall.
- Expect zero differing pixels. Any difference goes to the owner with both shots through dert.
- `glow-beam` and `glow-beam-own` must also pass their never-darker check.

**6. Final deploys, on the candidate commit**

| Run | Must show |
|---|---|
| `crowd-d256-night-near-lit`, twice | share ≤ 4.0 both times (criterion 2) |
| `crowd-d256-night-near` | gpu-actors mean ≤ 3.396 + 0.05 |
| `crowd-d256-near`, `crowd-d256`, `crowd-d256-night` | no slower than the parent commit beyond 0.05 |
| `frame-beam` | gpu-terrain no slower than the parent commit |
| `frame-beams` | only if terrain's shader source changed |

Take parent baselines only where no recent log exists. Check `frame` p99 (≤ 8 ms) and each system's max (≤ 3 ms) in every log.

**7. Finish.** Run check, analysis and one full suite on the candidate. Add the Harvest `perf:` line, and report learnings and backlog item C to the lead.

**Stop and report if:**
- V0 is not about 4.57.
- The decisions in section 2 say so.
- A and B together leave the share above 4.0.
- Any pixel differs.
- A guard run slows by more than 0.05 ms.
- Terrain's shader source would have to change.

Do not go on to D or to level distances without the owner.
