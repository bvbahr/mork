# task/beam design

## Remote beams

Why: the owner ruled (beam-round, many-beams = cheap-remote) for a cheaper path for others' beams that keeps wall
occlusion and the never-darker guarantee. The base kit has every player wield a flashlight, and eight of them miss the
terrain share and the GPU's by a wide margin; the own beam, walked per pixel, holds both. Nothing here is built: this
is what the next round reviews.

### What is known

- Valid eight-flashlight runs (`frame-beams`, the round of 2026-12-12): terrain p99 25.34 and 15.10 ms against 7,
  whole GPU p99 28.2 and 17.9 against 14, terrain mean 9.71 and 8.32 against 3.61 with no beam and 4.76 with the own
  beam alone. The eight beams cost 3.9 to 5.1 times the own beam's 1.2 ms of mean, not eight times, which says the
  beams overlap, or leave the frame, or both; the two runs the gate failed (diagnostics, 8.96 and 9.98 ms) show that one
  build's p99 ranges from 9 to 25 ms between runs, so what the frame holds differs run to run.
- The cost of a beam is paid per fragment inside its cone and range, a walk each, and is in the walk's steps beside
  surfaces, not its length or open air: blocks of 8 voxels and a range of 12 m saved nothing of it (probes of
  2026-12-12), and the front-only build is not told apart from two walks. Outside the cone or range a fragment pays the
  few instructions of the strength alone, before any walk.
- The picture takes the brightest of the lights at a fragment, channel by channel (`carried_tint`), so a beam that
  is not brighter than what a fragment already has changes nothing of it.
- Shorter reach, coarser steps for others' beams, or any approximation that lights less than the sim's walk, are
  darker than the sim, which the never-darker check (D-DN5S2O3ILYK6OQWP) fails. Only paths that light at least what the
  sim lights, with no change to what is lit, or that cost less for the same picture, are open.

### What is unknown

- Beams published, listed in the frame's uniforms, and inside the view (cone against the frustum and the fog's end) a
  frame, in the eight-flashlight run: the run records none of them.
- The fragments each beam lights, and how many beams light one fragment (the overlap).
- How much of the 4 to 6 ms the beams of players looking away from the camera cost, if any: a beam listed pays its few
  instructions per fragment even where it lights nothing.
- Why runs of the eight miss the near-meshed mark (two of four), which may be the same load.

### Candidates

1. A cheaper walk (coarser steps, shorter reach, a lower level of box): rejected. Steps and reach were probed and saved
   nothing, and a shorter reach or a coarser walk lights less than the sim's, which the check fails.
2. Cull before the walk, exactly: list only the beams whose cone meets the view (frustum, fog's end), on the CPU; and
   in the shader skip a beam whose strongest possible light (its strength at the fragment, which bounds the walk's
   result, colour channel by channel) is not above the fragment's tint, walking the strongest first. Exact: the picture
   does not change, so the check needs no new rule. Its gain is the overlap and the out-of-view beams, unknown until
   they are counted; none where beams do not overlap on screen.
3. A lit mask for others' beams: the cone job, which already builds each beam's box of opaque voxels, builds the
   voxels the beam lights as well (the sim's walk to each voxel of the cone, once, off the frame), and the fragment of a
   remote beam reads one bit and applies the strength, with no walk. The own beam keeps the walk, so the picture
   keeps the finer shadow where it matters most. Cost moves from the fragments (about a million a frame) to the voxels
   of a cone (about 22,000 for 20 m and 30 degrees, at 144 ns a point about 3 ms of a worker's time a beam, per pose it
   is rebuilt for), and the box's 75 KB a beam of storage and upload are the existing ones. Open: the mask is per
   voxel, the check and the walk are per point, so a mask that says unlit where a point inside the voxel is lit is a
   darker pixel than the sim; the mask must be the union over the points of a voxel's faces that the shader reads
   (conservative, so it may light a sliver the sim does not, which the picture is allowed), proved by the shader's
   Rust model over the rocky world as the walk's copy is. A turning beam rebuilds each pose a worker has time for
   (`MAX_CONE_JOBS_OUT` is 2), so its mask lags its pose by the job's time, a latency that must stay inside the
   check's settle rule.
4. Cached occlusion across frames: a beam whose pose and box are unchanged keeps its mask (candidate 3's mask, kept)
   or, in candidate 2's form, nothing to keep; a standing player's beam costs nothing after the first build. Part of
   candidate 3, not a path of its own.
5. Shadow maps for others' beams (the night design's second answer, `slice/night` DESIGN.md `cone-shadows`): each
   beam is a second draw of the visible world from its light, 1.1 ms for the whole view at the spike, so seven
   cost more than the walk saves; and a map of the coarse meshes shadows more than the voxels do, darker than the
   sim on far terrain. Rejected; D-ZS43UVPNS5JBWJAV, amended, already says no shadow pass.

### Recommendation

Measure, then candidate 2, then candidate 3 only if 2 does not fit.

1. Record the counts (below), at no cost to the picture: the beams published, listed and in view a frame, as timing
   lines in the frame run's report, and in a throw-away probe build the fragments each beam walks (an atomic counter
   read back at the end), to know the overlap. Repeat `frame-beams` with them, valid runs only.
2. Candidate 2 (cull the listed beams to those in view; walk the strongest first and skip a beam that cannot raise
   a fragment's tint), exact, so the check and the shader's model need only the new order.
3. If the eight still miss, candidate 3 for remote beams, with the conservative mask, the model test over the rocky
   world, and the never-darker check on `glow-beam` and a set with a watched beam over coarse terrain.

Why this order: the first two cost no light and cannot make a picture darker, and what the round did not record
decides whether candidate 3's work (a job, a layout, a mask rule) is needed at all.

### How it is measured

The same rule as the round (3 of 4 valid runs at most 7 ms of terrain p99, 3 of 4 at most 14 ms of whole GPU,
interleaved with its baseline, a run that fails its gate excluded and reported as a diagnostic), on the eight
flashlights (`frame-beams`) and with coarse terrain from 8 m (`frame-beams-coarse`), plus the own beam's four runs to
show it did not get dearer; the beam counts recorded this time in every run, the near-meshed misses looked at; the
never-darker check on `glow-beam`, `glow-beam-own` and `glow-beam-coarse` unchanged, 0 darker; the cone bench for any
job a candidate adds.
