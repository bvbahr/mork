---
status: accepted
importance: structural
date: 2026-12-08
read_if:
  - you change how chunks are meshed or drawn, or the view distance
  - terrain's GPU time goes over its share on the reference machine
refs:
  - core/src/world/mesh.rs#mesh_coarse
  - core/src/session.rs#RUN_QUADS
  - core/src/session.rs#page_header
  - client/src/terrain_cull.c#terrain_cull_list
  - core/src/content/client.rs#mesh_pages
---

# D-ZNEPML7YU2PGJMU4 Terrain fits its GPU share by drawing fewer quads: coarse meshes by distance, and runs of a page listed only when a face may point at the eye

## Context
The 128 m by 48 m view distance (D-CBCY4M2MH23FPM7A) drew terrain far over its 7 ms on rob1, where the cost is a fixed part plus a part per page drawn (L-GD2FKL5WRNUN7H5R): what is not drawn is the lever. Occlusion culling and coarse far meshes were the candidates (D-ZS43UVPNS5JBWJAV).

## Decision
- Chunks past the coarse step in use are meshed coarser. A step is content's shares of the view distance in use (client world.view_distance.coarse), so a session the server or the machine keeps short has its steps nearer. What coarser means depends on the ground:
  - Faceted ground, which the base set takes with U-TFPB65PGNLOFQHSQ, has no cells from afar. Its natural facets are the near ones, unchanged, and only built faces are joined (D-CBKJF3XGFVBKONXB). Both far levels show the same surface.
  - The old blocky ground, which some sets still use, is meshed in cells of several voxels. A cell is drawn if any voxel in it is solid, and a face towards another chunk is left out only where that chunk's own voxels hide it, so chunks at any two levels meet without a crack.
- A page's quads are grouped in runs; the page header carries, for each run, the facings its quads have. The client lists for drawing only the runs of a seen chunk that hold a face that may point at the eye.
- The session's mesh pages are derived from the view distance, the finest coarse step offered and content's pages per column at each level, not stated beside it: a player may turn to that step without joining again.
- No occlusion culling: with these the cave viewpoint, the worst flown, is within the share.

## Why
On rob1 every listed quad slot costs alike, filled or not, so fewer, larger far quads and skipping runs that face away cut the cost where it is paid. On the old ground, solid-if-any keeps a far hill's silhouette and never opens a hole; hiding a face only by the neighbour's real voxels makes the seam independent of how the neighbour is meshed. Shorter runs skip more but cost the client more CPU a frame; the run length trades the two. Occlusion culling would add main-thread work for a gain the face mask already took.

## Consequences
The whole view distance holds terrain's share on the reference machine from every viewpoint the scenario suite flies (slice/fit). A coarse cell of the old ground counts glass as solid, which is wrong once glass is translucent (B-SNHZZBNG722O3IQE, not pursued while glass is opaque). A view distance farther than the shipped one is a page count first (L-GD2FKL5WRNUN7H5R).
