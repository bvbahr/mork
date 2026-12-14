---
status: accepted
importance: structural
date: 2026-12-14
read_if:
  - you change how predicted builds are drawn or released
  - you change what Replica::settled counts or what the never-darker check judges
  - a predicted build flickers, or a shown slot waits
refs:
  - core/src/session.rs#JobKind
  - core/src/session.rs#OverlayRecord
  - core/src/replica/shown.rs#ShownState
  - core/src/replica/shown.rs#set_overlay
  - core/src/replica/shown.rs#clear_overlay
  - core/src/replica.rs#settled
  - core/src/session.rs#derived_predicted_slots
---

# D-FJ7Q2TFMHGGSNBPI A chunk with predicted edits is drawn from a shown slot a worker builds, and frames drawn from one are unsettled

## Context
A guessed build has to be drawn at once, including a broken block's hole. The replica must not hold the guess (D-LDJ3B6AJMREL5QJO). Mesh jobs run on workers that read fixed slots of the session block (D-AHGQ7ATNXARUGNTS), and the API thread changes the predictor's table while those jobs run. The never-darker check judges only frames drawn from the replica's state (D-XDQ52J3CWCCNGQVL).

## Decision
A chunk with entries that write the view is drawn from a shown slot: the resident chunk with those voxels written in, built by a worker from a voxel list kept in an overlay record of its own. The chunk and its neighbours mesh from that slot, never from the resident one. While any shown slot, releasing chunk or shown-sourced mesh is in play, the replica reports itself unsettled.

## Why
- Patching overrides into the mesh job's volume from a table the API thread changes would let a worker read while the table moves, or else make every mesh header carry the whole list.
- Putting the voxel list in every chunk slot's header would widen thousands of headers for a handful of shown slots. A separate region of overlay records, one per shown slot, leaves the headers as they are.
- Separate geometry drawn over the chunk mesh cannot hide a broken block.
- A frame drawn from a shown slot is not the replica's state, and its sky light still follows the authority's column tops (D-DN5S2O3ILYK6OQWP). Judging it would charge a guess to the light check. Calling it unsettled leaves such frames unjudged instead.

## Consequences
- A chunk holds at most two shown slots: the one drawn and one being built or still pinned by meshes in flight. A further change waits and is rebuilt once from the latest entries, so pins never need slots of their own, however deep the worker queue.
- Fewer slots than the reach-derived `2 * C` is allowed. It only sends more builds unpredicted, and these are counted; it never draws a wrong one.
- A chunk already drawing from a shown slot waits on it and never falls back to resident. A released chunk keeps its drawn mesh until a resident mesh at or after the landed version replaces it, so an acknowledged build never flickers back.
- Collision, beams and actor light keep reading the resident slot. A predicted roof leaves the column below sky-lit until the edit lands.
- Each change remeshes the chunk's neighbourhood twice, once on the guess and once on landing. That cost is counted (overlay jobs, shown remeshes, waits) in the run summary.
