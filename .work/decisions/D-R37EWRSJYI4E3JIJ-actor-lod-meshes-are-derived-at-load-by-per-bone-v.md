---
status: accepted
importance: structural
date: 2026-12-16
read_if:
  - you change how actors are drawn at a distance, or actor LOD
  - you add an actor kind or a mod's actor mesh
  - you consider a mesh simplifier or authored LOD meshes
refs:
  - core/src/actors/rigs.rs#Rigs::load
  - core/src/actors/glb.rs#Mesh
  - client/src/actors_render.c#actors_render_draw
  - core/src/content/client.rs#ClientContent
---

# D-R37EWRSJYI4E3JIJ Actor LOD meshes are derived at load by per-bone vertex clustering, their levels in client content

## Context
The actors' GPU share is paid per triangle and per vertex. At D256 the crowd was 0.72 ms over its 4 ms, and actors at
a crowd's distance are drawn at several triangles a pixel. The owner delegated how LOD meshes are derived from the
pinned meshes, and judges their look in play (slice/crowd-draw).

## Decision
- An actor kind's LOD meshes are derived by the core when the content block is filled, from the mesh the kind already
  has. Nothing is derived offline or shipped.
- Each bone's rigid part is simplified alone by vertex clustering. The grid is fitted to the part and searched for
  the level's share of its triangles, and each cell's vertex is the source vertex of least quadric error. Surviving
  faces keep their colour and get flat normals. A part never vanishes.
- The code is our own, not meshoptimizer.
- The derivation owes per-build determinism only.
- Client content states the levels: where each starts, in metres, and the share it keeps. The distances are global
  to every kind.

## Why
- On skelly's flat, per-face-coloured, open-shelled parts, topology-preserving edge collapse stalls at about 55 to
  75 % of the triangles with 5 to 12 cm of error. Clustering reaches a quarter of them at about 5 cm, under a pixel
  beyond 35 m. Simplifying per bone keeps every vertex on one rigid bone.
- Deriving at load gives every kind, a mod's included, its levels through one function. Offline derivation would
  add a second artefact beside the digest-verified asset packs, and a tool every mod would need.
- The clustering is small, and meshoptimizer is C++. The core cross-builds with a C compiler alone, and the arena's
  measure and fill passes need sizes that agree to the byte.
- A level is view data, reaching no sim, wire or digest, so D-276Z5EFVMZJ73CIW asks only per-build determinism of
  it.
- The levels are values in content (D-3POLEMZNRYHNLS6C), as terrain's coarse distances are (D-ZNEPML7YU2PGJMU4). A
  per-kind distance waits for a kind that needs one.

## Consequences
- The content block grows by each level's share of every kind's mesh, and the measured footprint is stated at
  freeze.
- A crowd within the first level's distance gains nothing from LOD. Culling and cheaper vertices are its levers.
