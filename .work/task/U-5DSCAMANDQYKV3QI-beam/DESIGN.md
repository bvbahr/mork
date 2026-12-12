# task/beam design

## Remote beams

Why: the owner ruled (beam-round, many-beams = cheap-remote) for a cheaper path for others' beams that keeps wall
occlusion and the never-darker guarantee. The base kit has every player wield a flashlight, and the eight-flashlight
case misses the terrain share and the GPU's; the own beam, walked per pixel, holds both. The owner's walk-all ruling
(beam-occlusion) is no budget exception, so the miss is open. Only the diagnostic count is built; neither cull is.

### What is known

- Valid eight-flashlight runs (`frame-beams`, the round of 2026-12-12): terrain p99 25.34 and 15.10 ms against 7,
  whole GPU p99 28.2 and 17.9 against 14, terrain mean 9.71 and 8.32 against 3.61 with no beam and 4.76 with the own
  beam alone. Two more runs failed their gate (diagnostics, p99 8.96 and 9.98 ms): one build's terrain p99 ranges from
  9 to 25 ms between runs, undiagnosed.
- Those means do not say what the eight beams cost each, or why they are cheaper than eight times the own beam's: the
  run records no beam counts, so overlap, beams out of view, differing frame contents and where the time goes in the
  walk are all open.
- The own beam's probes: blocks of 8 voxels and a range of 12 m saved none of its cost, and the front-only shader is not
  told apart from two walks; so the cost does not follow those two settings.
- A fragment takes the brightest of its lights, channel by channel (`carried_tint`, in `client/src/carried.h`).
- A shorter reach loses light the sim has, and a coarser traversal can leak light through walls the sim sees: either
  fails the never-darker check or the occlusion the owner ruled, so neither is open.

### What is unknown

- Beams published, listed in the frame's uniforms and surviving each test, per frame, in the eight-flashlight run.
- How many beams attempt a walk at a fragment, how many of those are clear with a positive contribution, and the
  distribution over the frame's fragments (the overlap).
- How the slow frames differ from the fast ones in those counts.
- Why two of four eight-flashlight runs miss the near-meshed mark.
- What a shadow map limited to a beam's reach costs: the spike's 1.1 ms is for the whole view, and seven limited views
  are not a measured multiple of it.

### Candidates

1. A cheaper walk (coarser steps, shorter reach): rejected for the reason above.
2. An exact cull before the walk: fewer beams reach the walk, the picture the same. Designed below.
3. A lit mask for others' beams, replacing their walk: exploratory only, below.
4. Shadow maps for others' beams: rejected under the owner's no-pass ruling (D-ZS43UVPNS5JBWJAV, amended) and because a
   map of the coarse meshes shadows more than the voxels do, darker than the sim.

### Recommendation

Count first (step 1), and let the counts say which of the two cull opportunities below is worth measuring; neither
count proves a timing saving, which only a timed build of the cull can show. The mask stays an exploration; it is not
a fallback.

#### Step 1: count, diagnostic build only

A probe build (`--beam-probe`) counts, and its timings are not acceptance timings (an atomic counter in the fragment
shader costs time itself); the acceptance runs of the cull are taken on the build without it. In the eight-flashlight
run (`frame-beams-probe`) and the coarse one (`frame-beams-coarse-probe`), the two opportunities are counted
independently each frame. Fragment counts are taken after early depth testing:

- **CPU opportunity:** the beams published, those `beams_seen` lists after its box and frustum test
  (`client/src/beams.c:100-113`), and of those the ones a conservative cone and view test rejects beyond it: the
  cone's bounding box (the soft edge's cosine, the reach and a voxel of margin, both coarse points inside it) outside
  the frustum.
- **Shader opportunity:** the attempted walks (a beam whose cone and range test passes, so that it walks) whose
  pre-walk bound cannot raise any running maximum, in the proposed order: beams sorted by that bound, strongest
  first, the running level, encoded strength and tint starting from what the carried lights already gave and
  taking each earlier beam's actual result, a coarse fragment's bound the larger of its two points'. A skippable
  walk is one whose bound is at most the running level, encoded strength and every tint channel. Sky and block light,
  which the shaders add after the beams, are not in the running maxima, so the count is a lower bound of what the cull
  could skip.

Besides those, per fragment, for terrain (fine and coarse apart) and actors:

- the distribution of unique beams per fragment (a beam counted once across a coarse fragment's two evaluations), as a
  histogram of attempted walks, of clear walks with a positive level, and of skippable walks; and the same counted per
  point evaluation (front and back apart on coarse terrain; otherwise identical to the unique counts);
- the own beam apart from the others: a histogram of the others' unique attempts and of the others' clear walks, the
  own beam's attempts, clear walks and skippable walks as counters, and the others' attempts at the fragments where the
  own beam also attempts, so that the combined own-plus-remote overlap is kept, not only the splits. The own beam is the
  listed beam whose slot holds a `MorkBeam.actor` equal to `MorkView.player_actor`.

Each frame's counts are read back four frames later, from the ring slot the GPU timer's result for that frame comes
from. The probe numbers frames itself for window membership, even without a timer. It matches timings by timer
frame number so a late, dropped or forgotten result is not mistaken for another frame's: the frames whose timing did not match are reported apart (unmatched), as are
the last frames not read at the end. Matched frames are split by their terrain GPU time against the 7 ms share into
slow and fast, so that the counts of slow frames can be set against the fast ones.

The runs are the round's: interleaved, valid runs only (a failed gate excluded and reported). The counts decide which
opportunity, if either, is worth building and timing as step 2.

#### Step 2: the exact cull

The aim is a picture identical to the one drawn without it, not within a tolerance: the cull rejects a beam at a
fragment only where the beam's whole contribution there is provably no more than what the fragment already has.

The bound, per fragment and beam, on the CPU where it removes a beam from the list and in the shader where it skips
a walk:

- The strength before any walk: the shader's `beam_at` level, `beam_eye.w * (1 - apart / range) * fade`, where `fade`
  includes the soft cone edge (0.06 in cosine, `BEAM_EDGE_COSINE`), not the sim's hard cone: a hard cone would remove
  light the picture shows.
- A coarse face has two points, the face nudged out and in; the bound is the larger of the two strengths, and a beam
  is rejected only if both are rejected.
- The CPU test against the view takes the beam's cone and range widened by the soft edge and a numerical margin, and
  the frustum plus the reach. Fog is no cutoff: the check and the terrain's light are before fog, so a beam in the fog
  still lights a fragment the fog then hides.
- The invariant the shader must keep is on three maxima that the fragment's result is built from: the level
  (`brightest`, the largest beam level), the encoded strength (`most`, the largest `pow(brightness(level), 1/GAMMA)`)
  and the tint (`tint`, the channel-wise largest of `colour * encoded`). A beam may be skipped only if it cannot raise
  any of the three. Sorting beams by strength and skipping those below the best is not enough: with differently
  coloured beams a weaker beam can raise a channel the strongest leaves low. Beams' colours are full value, so a
  beam's colour times its encoded strength is bounded channel by channel by its colour's channels times the bound
  above; the skip compares those bounds against the running `tint` channel by channel, and against `most` and
  `brightest`.
- Terrain (`client/src/terrain.c:240-263`) and actors (`client/src/actors_render.c:80-87`) combine the same maxima in
  their own shaders; both must keep the invariant, as actors also take the sky and block levels in the same maximum.

Verification: a picture of the culled build equals the picture of the uncropped, unsorted path, byte for byte on the
same shot, over: beams of different colours (one weaker that raises a channel the stronger leaves low), a point on the
cone's soft edge, a point at the range, a coarse face one side of which is in reach and the other not, a beam behind a
wall, a beam out of view whose cone reaches into it, an actor and terrain alike; the never-darker check
(0 darker) alone cannot show identity, as it only bounds from below. The shader's Rust transcription
(`shader_clear` and `shader_beam_light` in `core/src/world/cone/tests.rs`) gets the cull and is held to the uncropped
transcription over generated beams and faces.

#### The lit mask: exploratory, not an approved fallback

An idea only: the cone job, which builds each beam's box, would also build which voxels the beam lights, and a remote
beam's fragment would read a bit and apply the strength, with no walk. It would replace the approved per-pixel walk
(D-ZS43UVPNS5JBWJAV, amended on the owner's ruling), so it needs a decision revisit before anything is built, and these
objections stand first:

- A voxel partly behind a wall has clear and blocked sample points. A mask that is the union of them lights through the
  wall; one representative point darkens a clear sample. Neither a conservative nor an exact answer exists per voxel,
  and a rocky-world test cannot prove either guarantee universally. It could only be kept if it certified clear and
  blocked regions and kept the exact walk for the ambiguous voxels.
- Actors sample voxel interiors, not only faces.
- Pose and mask must be published together: today a turning beam can update its pose without rebuilding its box, and
  a mask built for an older pose would light the wrong place.
- Its cost is not established: neither the box's storage nor the cone bench's 144 ns a point says what a mask that
  certifies voxels costs to build, store and upload.

### How it is measured

The round's rule: 3 of 4 valid runs at most 7 ms of terrain p99, 3 of 4 at most 14 ms of whole GPU, interleaved with the
baseline build, a run that fails its gate excluded and reported as a diagnostic, on the eight flashlights
(`frame-beams`) and with coarse terrain from 8 m (`frame-beams-coarse`), plus the own beam's four runs to show it did
not get dearer. Step 1's counts are recorded in every probe run. The never-darker check on `glow-beam`,
`glow-beam-own` and `glow-beam-coarse` stays at 0 darker, and the picture-identity comparison of step 2 above is run on
the same viewpoints.
