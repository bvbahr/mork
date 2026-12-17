# Design

## Mesh LOD (step 2)

### Problem
Step 1 measured D256 at 4.71 ms of the actors' 4 ms share by day and 4.72 ms at night (Evidence, 1b). The night's carried
lights cost almost nothing, so fragments are not what the crowd pays for. Each zombie_1 (the shambler model) is 2,414
triangles and each player doll 14,914. In the bench's framing the whole crowd stands about 38 to 83 m from the eye
(`content/sets/trial.ts`'s `framing`). At 720p and a 70 degree field of view (514 px per metre at 1 m), a 1.8 m actor
there is 11 to 24 px tall: several triangles per covered pixel. The owner delegated how LOD meshes are derived. The
owner judges the look in play.

### What the pinned meshes are like
A throwaway measurement read the pinned meshes and ran meshoptimizer's simplifiers over them as a yardstick
(scratch scripts named after this unit, not kept):
- **Shape.** A mob mesh is flat-shaded: every triangle's three normals agree. Its faces are quads of four vertices,
  so it has two vertices a triangle (shambler: 4,828 for 2,414). It is coloured per face from 24 to 35 colours. Each
  of its 18 bones carries one rigid part (32 to 428 triangles). The parts are open shells with many border edges.
- **Edge collapse stalls.** Quadric edge collapse that keeps the mesh's topology (meshoptimizer's `simplify`) stops
  at 53 to 76 % of the triangles on these meshes, whether it runs per bone or over the whole mesh, and its error is
  already 5 to 12 cm when it stops. Colour borders, bone borders and open borders leave it few edges it may collapse.
- **Vertex clustering reaches the targets.** Clustering with a quadric-chosen vertex per cell (meshoptimizer's
  `simplify_sloppy`) gets close to its targets:
  - per bone, it keeps 0.30 of the shambler's triangles with at most 4.7 cm of error, and 0.20 with 5.4 cm;
  - over the whole mesh, it keeps 0.47 with 4.1 cm, and 0.22 with 4.9 cm;
  - on the doll's part models, targets of 0.5, 0.35 and 0.25 give 0.47, 0.32 and 0.23, with at most 6.5 cm;
  - below about 0.15, whole small parts vanish.

  These errors are geometric: how far a vertex moved. They do not bound changes to the silhouette, the colour or the
  shading. No per-bone result at a target of 0.5 was taken; the 4.1 cm figure is the whole mesh's.
- **Grid alignment matters.** A plain clustering with the cell's mean as its vertex and a grid anchored at the
  actor's origin did worse: 0.41 of the shambler at 5.8 cm, and nothing gained below a 5 cm cell. The models'
  vertices lie on a lattice of their own, so a grid's phase decides what merges. The count of survivors is therefore
  not monotonic in the grid's resolution: two vertices at 0.49 and 0.51 of the longest axis are apart at two cells and
  merged at three.

### Derivation: at load, in the core
Recorded as D-R37EWRSJYI4E3JIJ. The levels are derived when the content block is filled
(`core/src/actors/rigs.rs#Rigs::load`), from the mesh the kind already has: a mob's GLB (`core/src/actors/glb.rs#Mesh`),
or a doll's mesh once its parts are assembled. Each level is a `Mesh` in the content block beside the full one. No file
is written, and nothing is fetched or shipped.
- **Why not offline.** The pinned asset packs are skelly-assets' releases, verified by digest
  (D-6APLHSJFZUOZ2F3A, D-KRHM3ETE3FE6CWUA). Derived files would be a second artefact to build, version, verify and
  ship beside them. A mod's meshes would also need our tool run on them. The derivation is cheap at load: a few
  thousand triangles a kind, done twice, once to measure the block and once to fill it. The client already derives
  terrain's coarse meshes at runtime (D-ZNEPML7YU2PGJMU4).
- **One path for every kind.** The derivation takes a `Mesh` and the levels, so mobs, dolls, and later dressed
  dolls, go through one function.
- **The server derives nothing.** Only the client loads `Rigs`. The server reads no actor mesh.

### Allocation path
The levels follow the content's one path into the block:
1. `ClientContent` validates `world.actor_lod` when it loads.
2. `capi/src/actors.rs#ContentFiles::read` keeps the validated levels beside the kinds' files.
3. `ContentFiles::place` hands them to `Rigs::load`. That one call runs in both passes: the footprint's measuring
   arena and the block's filling arena.
4. The search's scratch (welds, cells, quadrics, candidate results) is transient heap at load. Only each level's final
   vertex and index slices are placed in the arena.

Measuring and filling therefore place the same slices. Step 2a's tests check two things:
- the measured size equals the filled size;
- two derivations give identical vertex and index values. Values are compared, not the bytes of a `Mesh`, which
  holds pointers.

### Valid input
The derivation is defined over a mesh in which every vertex has a finite position and normal. A mesh with a nonfinite
position or normal is broken, and its load fails as a broken file does (`LoadError::Broken`): today's GLB reader checks
bone indices per vertex (`core/src/actors/glb.rs#Mesh::from_glb`), not finiteness.
- **A face whose corners name more than one bone** belongs to no part. A kind that has one is drawn at full detail at
  every level, and the kind's `Lods` say so (`mixed_bone_faces`): the load has no log to note it in. The full mesh is
  drawn today as it was.
- **A face whose corners carry different colours** is supported. Each output corner keeps the colour of the source
  corner it stands for, so no rule of one colour per face is assumed.

### Algorithm: per-bone vertex clustering, our own
For each level, each bone's part is simplified on its own, so no triangle ever spans two bones and every vertex keeps
its rigid bone. The part's target is the level's share of its triangles, rounded down.
1. **Weld.** The part's vertices are welded by position.
2. **Grid.** The grid is cubic. It is fitted to the part's bounding box with r cells along its longest side. A part
   whose bounding box has zero extent along its longest side has no grid, and every level keeps it as it is.
3. **Representative.** Each cell's vertex is the cell's source vertex with the least quadric error. The quadric is
   the sum of the area-weighted planes of the triangles touching the cell's vertices. A source triangle of zero area
   has no plane: it adds nothing to any quadric, so no plane is ever normalised from a zero-length normal. It is
   still a source triangle, and the survivor check below judges it like any other. Ties go to the lowest index.
4. **Survivors.** A source triangle survives when its corners fall in three different cells and the representatives
   form a triangle of non-zero area, its normal finite. A survivor that repeats the same three cells in the same
   winding is dropped, keeping the larger source triangle, or the lower index on a tie. Zero-area survivors are
   discarded before any normal is computed.
5. **Search.** Counts are not monotonic in r, so the search does not bisect. It evaluates every r from 1 to a bound
   fixed in code (64, past the models' lattice on their largest part). It keeps the result with the most survivors
   at or under the target, at least one; on a tie, the smallest r.
6. **Fallback.** If no candidate qualifies, the level keeps the original part unchanged. That covers parts with
   nothing left and small parts that cannot reach their target.
7. **Output.** Each survivor's normal is recomputed flat from the representatives. A corner is shared only by faces
   of one cell, one normal and one colour, as the source's quads share theirs.

Step 2a's tests for this:
- a part whose survivor count is not monotonic in r, where the search picks the best candidate;
- a tiny part, and a part that every candidate empties, both kept whole by the fallback;
- a part with zero-area source triangles, whose quadrics stay finite;
- a part whose bounding box has zero extent, kept whole;
- a mixed-bone face, which keeps its kind at full detail;
- a mixed-colour case, where differently coloured source corners map to the same representative: each surviving
  corner keeps its own source corner's colour, and corners of different colours are not shared;
- collinear representatives, discarded as zero-area;
- a nonfinite position, refused as broken;
- a pinned mesh derived twice, with identical values.

Why the code is our own rather than meshoptimizer:
- The algorithm is small.
- meshoptimizer is C++, and the core cross-builds to windows-gnu with a C compiler alone (`core/Cargo.toml`, on
  ring).
- Our own code fits the allocation path above.

### Determinism
D-276Z5EFVMZJ73CIW governs the sim and worldgen. It says nothing of view data. What requires the derivation to repeat
exactly is the arena and this slice:
- the measured and the filled block must agree;
- the plan's test asks the same output for the same input on the same build.

Cross-platform identity is not needed. The derived meshes stay in the client: they reach no sim, no wire and no
content digest, and `ContentFiles::read` already keeps the client's own files apart from the shared content. So the
derivation is a pure function of the mesh and the levels:
- cells keyed by integers;
- sums in source order, in f64;
- no hash-map iteration;
- ties broken by index.

No golden digest pins the output: it would move with every deliberate change to the derivation and prove nothing more
(L-6DHJHC7BSF6ZVBJG).

### Levels and switch distances, in content
Client content holds the levels, beside terrain's `coarse_beyond_m`: `world.actor_lod`, a distance in metres where
each level starts and the share of triangles it keeps (D-3POLEMZNRYHNLS6C: values in content, the mechanism in the
engine). Validation refuses:
- a list whose distances do not grow;
- a share that does not fall;
- a share outside (0, 1);
- more than three derived levels.

Levels are tuning, not a mesh property, so they live in the client's own content and not in the peer-shared content.

The provisional defaults, chosen where a level's geometric error projects to about a pixel:

| Level | Starts at | Keeps | Yardstick error | At its start |
|---|---|---|---|---|
| 0 | 0 m | the whole mesh | 0 | |
| 1 | 20 m | 0.5 | about 4 cm (whole mesh) | about 1 px; the actor is 46 px tall |
| 2 | 35 m | 0.25 | about 5 cm | about 0.7 px; 26 px tall |

A pixel of geometric error does not prove a switch unseen. Recomputed flat normals and open borders can change the
shading visibly even below a pixel. The owner judges both thresholds in motion: moving through them and hovering about
them, with animated mobs and dolls. Hysteresis is added only if repeated switching at a threshold is objectionable; it
would not hide a single visible transition, which is the distances' and the shares' to fix.

The distances are global for every kind. A kind much larger than a person would want its own distances later, as a
field of its entry (D-X2RP3UPR2HQ62XAI). None is built until a kind needs one.

### What the GPU may save: a hypothesis
A linear fit to step 1's two day points (D128 at 334k triangles: 2.61 ms; D256 at 643k: 4.71 ms) gives about 0.33 ms
plus 6.8 µs per thousand triangles drawn, upload included. The night points give 6.9 µs.

The two points change the instance count and the geometry together, so the fit cannot say how the cost divides
between them:
- **Vertices.** The vertex shader makes three palette fetches a vertex (`client/src/actors_render.c`'s `ACTOR_VS`).
- **Actors.** The upload grows with the rows (`actors_render_upload`), and LOD leaves the rows as they are.
- **Draws.** There is one draw per occupied group, and mixed levels make more groups (`actors_render_draw`).

**Hypothesis.** If the cost is dominated by geometry, D256 on the bench draws about 172k triangles: every crowd actor
beyond 35 m at level 2, and the bench's own doll counted at full detail. That would be about 1.5 to 1.6 ms of the share
against 4.71, and D128 about 1.0 ms. This is a hypothesis to test, not a bound or a promised saving.

Step 2b reports, separately for each of the four crowd-d runs:
- vertices and triangles drawn;
- occupied draws;
- actors;
- upload p99.

**The limit.** A crowd packed within 20 m of the eye draws level 0 and costs what it does today. Per-actor culling
(the half behind the eye) and cheaper vertices (step 5) are the levers that remain.

### Footprint
Each derived level adds roughly its share of the full mesh's bytes to the content block:
- the shambler's full mesh is about 241 KB, and its two levels add about 200 KB;
- the doll's is about 1.49 MB, and its levels add about 1.23 MB;
- for the base content's four kinds, about 1.9 MB in all, against the 64 MiB `content_block_budget_kib`.

That estimate is plausible, not a ceiling: fallback parts and corners split by normal and colour can exceed the
assumed ratios. Step 2a reports the actual block bytes at freeze, the increment and the total.

### A mod's meshes
A mod's kind resolves to a mob GLB or a doll through the manifest, as every kind does. Its levels are derived at load
by the same function, at the client's levels, under the contract above:
- a broken mesh fails its load;
- a kind with mixed-bone faces is drawn at full detail;
- a part that cannot be simplified to its target keeps its original geometry under the fallback.

A mod ships no LOD meshes and needs no tool.

### Drawing by distance (step 2b)
- **The core picks the level.** Each pump gives every actor the last level whose `from_m` its distance from the
  camera has reached (`Rigs::level_at`): the distance is the 3D length of the camera-relative offset the pump already
  computes, and a level starts at its distance exactly. There is no hysteresis. A kind with mixed-bone faces has no
  parts to simplify and is drawn whole at every distance.
- **The rows follow.** `Table::pump` orders rows by kind, then level, and writes one range for each (kind, level)
  pair, occupied or not (`MorkActorsView::ranges`, indexed `kind * level_count + level`, sized from the declared
  kinds and levels). The renderer makes one instanced draw for each occupied pair.
- **The mesh call.** `mork_core_actor_mesh` takes a level, and `mork_core_actor_levels` counts them.
- **The distances stay in content.** `Rigs::load` takes `world.actor_lod` whole, so a level's shares and its
  distance reach the core together.

### Posing far actors less often (step 3b)
- **In content.** `world.actor_pose` holds `far_from_m` and `every`, validated beside `actor_lod`
  (`ClientWorldContent::validate_actor_pose`: the distance at least 1 m, `every` from 1 to 16) and handed to the rigs
  by the client's content load (`Rigs::with_far_pose`). The rigs pose every actor every pump until given a rate, so
  the tests that do not name one are unchanged, and `every: 1` is the unstaggered client (every actor posed every pump).
- **The schedule is a phase an actor keeps.** A far actor (`Rigs::is_far`: its 3D distance from the camera, the one
  the level pick measures, at or past `far_from_m`) takes a phase on entering the far population: the first of the
  least-held phases, counted per phase (`Table::phase_counts`, fixed at the cap of 16, kept as actors leave, go near,
  are seen from their own eyes or despawn). It is posed in the pumps whose `Table::schedule` (the pumps made modulo
  `every`, apart from the public counter, which wraps) is its phase. The share a pump poses is then even whichever
  slots the crowd stands in once balanced, steady state and not a per-pump bound (the first pump poses everybody,
  and an actor newly far is posed at once, off its phase); a rule on the slot, `(pump + slot) % every`, poses all of
  slots 0, 2, 4 at once with `every` 2. A continuously far actor is posed once in every `every` pumps after the immediate entry pose, while continuously far, and one that stays far is never starved by those that
  cross the distance: its phase is its own until it leaves. Ties break by the lowest phase, so the same on the same
  build. The phases of every actor that leaves in a pump are freed before any is given, so actors that leave and
  arrive together do not unbalance the crowd; but the share is even only while arrivals fill what departures empty:
  selective departures (all of one phase) leave it uneven until replacements arrive, as the persistent actors keep
  their phases.
- **Held poses.** A far actor's pose is kept in a second palette, a row a slot (`Table::poses`), sized at freeze like
  the palette: 2,400 bytes a slot with the base kinds' 50 bones, 650,400 bytes for the 271 slots of a D256 day client
  (255 crowd and 16 player; 270 at night). A
  pump that does not pose it copies the row into its place in the pump's palette, a copy of the pose's floats in
  place of the composer's cycles; placement, level, light and wielded item are the pump's own, so a held actor still
  moves and is lit as it is. Only the pose is last posed.
- **A first pose does not wait.** An actor is posed at once, whatever its turn, when it has no held pose: new to the
  table (`spawn`), or not far in the pump before (a pump it is near or seen from its own eyes in clears the held pose,
  so one that comes near is posed every pump and one that goes far again, or is let go of by its own eyes, is posed in
  its first far pump). The actor seen from its own eyes is never far, and a mob seen so has no row.
- **A row is a function of its actor.** A row's floats past its kind's bones are zeroed each pump, not left as the
  last tenant's, so a row compares equal by actor whatever row it moved to.
- **Cost.** A near pump poses every actor as before; a far actor costs a copy, and one pose in `every`.

## Announced capacity (step 7)

### Problem
The told tracer joined a base-set client to a demo-horde server: told all 48 zombies, it drew 15. The client sizes
its drawn table from its own content (`world.remote_actors`, 16 in base) before it connects, while the told set and
the remotes are already sized from the server's announced slots. Which actors a client can meet is the server's
world, so the table's size has to follow the server's announcement; the client's content can only bound it.

### Why at join, and why it stays static
The session block is already sized from the announcement (D-VJ4AJBXXRDPTBKNA) and frozen when filled
(D-PSG42SGCEEZ762OS), so the table joins the told set and the remotes there: no new lifetime, no resize. The GPU
buffers follow the table, as they are made at the session's start, after the block is filled.

### The bound, and past it: the owner's ruling
Every option draws all 48 on demo-horde, which announces 56 slots (8 seats and 48 zombies). They differ on a server
announcing more than the client can hold, where an actor the server knows could hunt the player undrawn: that is a
behaviour the player meets, so the owner ruled it (2026-12-17, drive-calls/2026-12-17-drawn-capacity): option A with
A-refuse, base's most 256. Every set the repo ships announces at most it, so the refusal meets only third-party or
misconfigured servers; the options below are kept for what was weighed.

What bounds the choice today:
- A drawn slot costs about 5 KB with the base kinds (two palette rows of 2,400 bytes and the slot's own fields), and
  one row of the GPU palette image, so the table's height is also bounded by the GPU's largest image.
- A valid announcement may name up to `MAX_SERVER_ACTORS` (16,384) slots, but the client draws at most
  `MAX_DRAWN_ACTORS` (4,096), crowd included.
- The told set and the remotes already scale with the announcement whatever is chosen; only the drawn table is bound
  by A.
- `open_session` asks for one footprint and allocates it: the view-distance fallback D-VJ4AJBXXRDPTBKNA describes
  for a session over the budget is not built.

The options:
- **A: the announcement, bounded by the client's declared most** (decided). The table holds
  `min(announced, world.remote_actors)` beside the crowd. Base's `remote_actors` rises to 256, the player's own actor
  among them: the milestone's target and the owner's bound, not a guarantee of every mix, as D256 is one zombie-heavy
  bench with two dolls (held by day and by night), not a server-told frame of every mix. The drawn table's worst case
  is then the client's own figure, about 1.3 MB, not the session block's (the told set and the remotes still follow the
  announcement). Past the most, a sub-choice:
  - **A-refuse** (decided): a client that draws the server's actors declines, at the content stage, a server
    announcing more slots than it draws, with a reason the player reads; a client that draws none (headless, no
    assets) joins as before, since it has nothing to leave undrawn. No actor is ever known and undrawn. Slightly more
    than A-hide: a decline reason on the wire (a protocol change), its text, and a detail of its own naming both
    counts, as both peers log what differed.
  - **A-hide** (not chosen): the join is held and the actors past the table's rows go undrawn while it is full, as today, drawn as
    rows free. Admission is first come, not nearest threat. The smallest change.
- **B: the announcement alone.** More work than A, not less: the client's ceiling (4,096) and the GPU's image height
  must become explicit limits with a policy for a server past them, and the budget fallback would have to be built.
  Up to about 20 MB of drawn table at the ceiling, more graphics memory, and frame cost unmeasured past 256.
- **C: the server announces a per-client most**, and the client sizes from it. The most work: a protocol change, and
  a bound the server enforces on the told population a client retains (every actor held until its expiry,
  `capi/src/told.rs`, not only those in interest now), which nothing computes today.
