---
status: accepted
importance: structural
date: 2026-12-05
read_if:
  - you change an actor kind's habitus, the camera's eye or spawning
refs:
  - core/src/content/habitus.rs#MorkHabitus
  - core/src/content/server.rs#ServerPlayersContent
  - server/src/actors.rs#spawn_state
  - core/src/actors/doll.rs#validate_eye_height
  - core/src/movement.rs#stand
  - core/src/world/store.rs#ChunkStore::topmost_below_seeded
  - core/src/world/store.rs#ChunkStore::seed_top
  - server/src/actors.rs#search_columns
  - server/src/actors.rs#stand_in_rows
  - server/src/sim.rs#Sim::admit
  - server/src/gate.rs#Full::Walled
---

# D-2A5WZM4ZFZPHHUAU The eye height is shared body geometry, and seats spawn in spaced columns

## Context
The client's camera reads the eye height, but it sits in the habitus that server and client must share.

## Decision
The eye height is part of each actor kind's peer-shared habitus, and seats spawn in columns spaced by a content value along x (0 lets scenarios stack them). A seat whose column has no room for the player's box over its ground stands in the nearest column along x with room, up x first, within the bound `server/src/actors.rs#search_columns` sets; a join that finds none tries the next vacant seat, and is declined only when none has room.

## Why
The eye height is body geometry: the server measures dig and place reach from the eyes, and prediction needs one habitus on both sides. Spacing by seat is deterministic and needs no search for a column unless the seat's own is walled. The fallback search is bounded by content already there, the box and the spacing: far enough to get the box past a pillar as wide as itself, and short of half way to the next seat so that neighbouring seats' searches never meet; so it costs a few columns at most; trying the next vacant seat keeps one walled seat from closing the server to new players (owner 2026-12-10, walled-seat-0: next-seat); declining is the only answer that never places a player in rock (owner, pillar-fallback: next-column, "as long as we don't place them inside a block").

## Consequences
- Changing the eye height changes the full digest, so server and client must agree on it.
- Since task/spawn-standing (2026-12-10) a new player stands on the highest solid ground over the columns its box covers, buildings and edits included, with headroom for its box, found at the join: it never lands in solid ground nor falls to its first footing. A spawn column is a function of the seat unless the seat's column is walled to the world's top: then the nearest column with room within the seat's search; a seat with none stays vacant and the join takes the next vacant seat with room, or is declined when no vacant seat has any (told as ServerFull), at most capacity.players searches (task/spawn-next-column). Which surface to stand on stays the highest (owner, spawn-fetch: keep-highest, revisit in a real world).
- A walled seat costs a search per vacant seat tried. On the old ground that is about 1.5 ms each in a loaded debug build, and its bound under the tick budget is B-YIFTV4QNLUXLC2ON's. On facets `stand_in_rows` searches, rows as well as columns, and asks the voxels first: all eight seats walled took 2.47 ms on deb19.
- The eye height is no longer free tuning for a kind drawn as a doll: it must lie within 1 cm of the doll's standing eye, or the kind fails at load (2026-12-08, slice/avatar).
