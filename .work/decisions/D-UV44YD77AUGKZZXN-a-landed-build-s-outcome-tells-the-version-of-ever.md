---
status: accepted
importance: structural
date: 2026-12-29
read_if:
  - you change what BuildOutcome::Landed tells, or how many chunks one build may change
  - a predicted dig or place over a chunk's border flickers
refs:
  - core/src/protocol/chunk_versions.rs#ChunkVersions
  - core/src/predict/builds.rs#Builds::land_unresolved
  - server/src/sim.rs#apply_edit_plan
---

# D-UV44YD77AUGKZZXN A landed build's outcome tells the version of every chunk it changed

## Context
On faceted ground one build changes up to four chunks, and their edits reach the client on their own: one can still be with a worker, or lost and fetched again, when the first is there. The outcome told the version of the first chunk only, so the client let its whole guess go with that one and the old ground of the others showed again.

## Decision
A landed build's outcome tells the version of every chunk it changed, each other chunk as its step from the first. The client holds its guess in each chunk against that chunk's own version.

## Why
- The client can't work the versions out: its own plan may differ from the server's, and other players' edits move a chunk's version too.
- Waiting for the edits themselves fails where one is lost: a chunk fetched again brings the ground without the edit, and only a version says that it holds it.
- One outcome a chunk would double the cases of a lost one, and fill a seat's ring faster than its size allows for.
- A step instead of a position keeps the entry short. It is measured from the build's own voxel, which both ends know, whatever either planned.
- An outcome takes room only for the chunks it names. With room for three in each, every build cost 15 bytes more, four times over: 14.4 kbit/s for who builds every tick, and the limit for edits was broken by it (load scenario, 2026-12-29).

## Consequences
- An edit in a chunk the outcome doesn't name goes with the first chunk, as before.
- A newer edit by another takes the voxel from what is walked on at once, but not from what is drawn. A guess taken out of the drawing early would have the chunk built anew from the old ground whenever a second guess stands in it.
- A build that could change more chunks, or one further away, needs a wider form: the bound is held by an assertion on both ends.
