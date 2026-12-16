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
  - capi/src/actors.rs#ContentFiles
  - core/src/actors/lod.rs#derive
  - core/src/content/client.rs#ClientWorldContent
  - client/src/actors_render.c#actors_render_draw
  - core/src/content/client.rs#ClientContent
---

# D-R37EWRSJYI4E3JIJ Actor LOD meshes are derived at load by per-bone vertex clustering, their levels in client content

## Context
At D256 the crowd was 0.72 ms over the actors' 4 ms GPU share. Actors at a crowd's distance are drawn at several
triangles a pixel. The owner delegated how LOD meshes are derived from the pinned meshes, and judges their look in play
(slice/crowd-draw).

## Decision
- Actor LOD meshes are derived by the client's core at load, from each kind's own mesh.
- They are derived by vertex clustering, one bone's part at a time.
- The code is our own.
- The levels are client-local content.

## Why
- **Clustering, not edge collapse.** On skelly's flat, per-face-coloured, open-shelled parts, topology-preserving
  edge collapse stalls at about 55 to 75 % of the triangles, with 5 to 12 cm of error. Clustering reaches about a
  quarter at about 5 cm.
- **Per bone.** Simplifying each bone's part alone keeps every vertex on one rigid bone.
- **At load, not offline.** Every kind, a mod's included, gets its levels through one function. Offline derivation
  would add a second artefact beside the digest-verified asset packs, and a tool every mod would need.
- **Our own code, not meshoptimizer.** The clustering is small. meshoptimizer is C++, and the core cross-builds with
  a C compiler alone.
- **Client-local levels.** The derived meshes reach no sim, no wire and no content digest. So same-build
  repeatability, which the content block's measure and fill need, is all they owe. Cross-platform identity is not
  needed.
- **Values in content.** The levels are tuning, and tuning lives in content (D-3POLEMZNRYHNLS6C), as terrain's coarse
  distances do (D-ZNEPML7YU2PGJMU4).
