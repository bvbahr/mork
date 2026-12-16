# Design

## Mesh LOD (step 2)

### Problem
Step 1 measured D256 at 4.71 ms of the actors' 4 ms share by day and 4.72 ms at night (Evidence, 1b). The night's carried
lights cost almost nothing, and the share grows with the crowd in step with its triangles, so the draw is paid per
triangle and per vertex, not per fragment. Each zombie_1 (the shambler model) is 2,414 triangles and each player doll
14,914. In the bench's framing the whole crowd stands about 38 to 83 m from the eye (`content/sets/trial.ts`'s
`framing`), where a 1.8 m actor is 11 to 24 px tall at 720p and 70 degrees (514 px per metre at 1 m). That is
several triangles per covered pixel. The owner delegated how LOD meshes are derived. The owner judges the look in play.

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
  `simplify_sloppy`), run per bone, keeps 0.30 of the shambler's triangles with at most 4.7 cm of error and 0.20 with
  5.4 cm. Over the whole mesh it keeps 0.47 with 4.1 cm and 0.22 with 4.9 cm. The doll's part models give 0.47,
  0.32 and 0.23 for targets of 0.5, 0.35 and 0.25, with at most 6.5 cm. Below about 0.15, whole small parts vanish.
- **Grid alignment matters.** A plain clustering with the cell's mean as its vertex and a grid anchored at the
  actor's origin did worse: 0.41 of the shambler at 5.8 cm, and nothing gained below a 5 cm cell. The models'
  vertices lie on a lattice of their own, so a fixed grid's phase decides what merges. A grid fitted to each part and
  searched for the target, as the yardstick's is, does not have this problem.

### Derivation: at load, in the core
Recorded as D-R37EWRSJYI4E3JIJ. The levels are derived when the content block is filled (`core/src/actors/rigs.rs#Rigs::load`), from the mesh the kind
already has: a mob's GLB (`core/src/actors/glb.rs#Mesh`), or a doll's mesh once its parts are assembled. Each level
is a `Mesh` in the content block beside the full one. No file is written, and nothing is fetched or shipped.
- **Why not offline.** The pinned asset packs are skelly-assets' releases, verified by digest
  (D-6APLHSJFZUOZ2F3A, D-KRHM3ETE3FE6CWUA). Derived files would be a second artefact to build, version, verify and
  ship beside them. A mod's meshes would also need our tool run on them. The derivation is cheap at load: a few
  thousand triangles a kind, done twice, once to measure the block and once to fill it. The client already derives
  terrain's coarse meshes at runtime (D-ZNEPML7YU2PGJMU4).
- **One path for every kind.** The derivation takes a `Mesh` and the levels, so mobs, dolls, and later dressed
  dolls, go through one function.
- **The server derives nothing.** Only the client loads `Rigs`. The server reads no actor mesh.

### Algorithm: per-bone vertex clustering, our own
For each level, each bone's part is simplified on its own, so no triangle ever spans two bones and every vertex keeps
its rigid bone:
1. **Weld.** The part's vertices are welded by position. Normals and colours are set aside: a level's faces are flat,
   and each surviving face keeps its source face's colour.
2. **Grid.** The grid is cubic. It is fitted to the part's bounding box with r cells along its longest side.
3. **Representative.** Each cell's vertex is the cell's source vertex with the least quadric error. The quadric is
   the sum of the area-weighted planes of the triangles touching the cell's vertices. Ties go to the lowest index.
4. **Survivors.** A source triangle survives when its corners fall in three different cells. A triangle that repeats
   the same three cells in the same winding is dropped, keeping the larger source triangle, or the lower index on a
   tie.
5. **Search.** r is searched by bisection for the most triangles at or under the level's share of the part. A part
   never vanishes: if no grid keeps a triangle under the share, the coarsest grid that keeps one is used.
6. **Output.** Each survivor's normal is recomputed flat from the representatives. Corners are shared only by faces
   of one cell, one normal and one colour, as the source's quads share theirs.

This is the yardstick's algorithm, run per bone, with the never-vanish rule added. Why it is our own code rather
than meshoptimizer:
- The algorithm is small.
- meshoptimizer is C++, and the core cross-builds to windows-gnu with a C compiler alone (`core/Cargo.toml`, on
  ring).
- Our own code works over the arena's measure and fill passes (`core/src/actors/arena.rs`) with the order of every
  sum fixed in code.

### Determinism (D-276Z5EFVMZJ73CIW)
A level is view data. It reaches no sim, no wire and no content digest, so per-build determinism is what it owes, and
the arena needs that already, as the measured and the filled block must agree to the byte. The derivation is a pure
function of the mesh and the levels:
- cells keyed by integers;
- sums in source order, in f64;
- no hash-map iteration;
- ties broken by index.

Step 2a's test derives a pinned mesh twice and compares the levels byte for byte. No golden digest pins the output:
it would move with every deliberate change to the derivation and prove nothing more (L-6DHJHC7BSF6ZVBJG).

### Levels and switch distances, in content
Client content holds the levels, beside terrain's `coarse_beyond_m`: `world.actor_lod`, a distance in metres where
each level starts and the share of triangles it keeps (D-3POLEMZNRYHNLS6C: values in content, the mechanism in the
engine). Validation refuses a list whose distances do not grow, a share that does not fall, a share outside (0, 1),
and more than three derived levels. Levels are tuning, not a mesh property, so they live in the client's own content
and not in the peer-shared content.

The defaults, chosen by a 1 px rule (a level starts where its measured error projects to about a pixel):

| Level | Starts at | Keeps | Error (shambler, yardstick) | At its start |
|---|---|---|---|---|
| 0 | 0 m | the whole mesh | 0 | |
| 1 | 20 m | 0.5 | about 4 cm | about 1 px; the actor is 46 px tall |
| 2 | 35 m | 0.25 | about 5 cm | about 0.7 px; 26 px tall |

The distances are global for every kind. A kind much larger than a person would want its own distances later, as a
field of its entry (D-X2RP3UPR2HQ62XAI). None is built until a kind needs one. There is no hysteresis: at about a pixel
of error a switch is not seen, and the owner's look in play is the test of that.

### What the GPU saves
A linear fit to step 1's two day points (D128 at 334k triangles: 2.61 ms; D256 at 643k: 4.71 ms) gives about
**0.33 ms plus 6.8 µs per thousand triangles drawn**, upload included. The night points give 6.9 µs. Two points do
not tell triangles from vertices apart. A level's flat faces cost up to 1.1 times as many vertices a triangle as the
source's quads (yardstick: 2.03 to 2.17 against 2.0), so the estimates below add a tenth to the triangle part as an
upper bound.

- **D256 on the bench.** Every crowd actor stands beyond 35 m, so all draw level 2. That is 254 zombies at 604
  triangles and the crowd doll at 3.7k. Counting the bench's own doll at full detail is an upper bound. The total is
  about 172k triangles, about **1.5 to 1.6 ms**, against 4.71: about 3.1 ms saved, 2.4 ms under the share.
- **D128 on the bench.** It is framed from farther still: about 95k triangles, about 1.0 ms.
- **A horde around a player.** For example, 64 actors within 20 m, 96 from 20 to 35 m and 96 beyond. That is about
  330k triangles, about 2.6 ms.
- **The limit.** A crowd packed within 20 m of the eye draws level 0 and costs what it does today. LOD does not
  help there. Per-actor culling (the half behind the eye) and cheaper vertices (step 5) are the levers that remain,
  and step 2b's runs show whether the bench needs them.

### Footprint
Each derived level adds its share of the full mesh's bytes, times up to 1.1 for vertices, to the content block:
- the shambler's full mesh is about 241 KB, and its two levels add about 200 KB;
- the doll's is about 1.49 MB, and its levels add about 1.23 MB;
- for the base content's four kinds, about 1.9 MB in all, within the 64 MiB `content_block_budget_kib`.

Step 2a's code states the measured footprint at freeze.

### A mod's meshes
A mod's kind resolves to a mob GLB or a doll through the manifest, as every kind does. Its levels are derived at load
by the same function, at the client's levels. A mod ships no LOD meshes, and needs no tool. The never-vanish rule
keeps every bone's part. A mesh already coarse yields levels close to its own count, because the search keeps the
most triangles at or under the share.

### Left to step 2b
These follow from the derivation and are 2b's to build: the core picks each actor's level by its distance and orders
the rows by kind and then level, so each (kind, level) pair is one instanced draw; and the mesh call gains a level.
