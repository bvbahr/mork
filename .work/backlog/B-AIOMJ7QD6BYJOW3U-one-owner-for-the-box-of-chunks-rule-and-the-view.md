---
created: 2026-12-08
---

# B-AIOMJ7QD6BYJOW3U One owner for the box-of-chunks rule and the view's bound

## Why
core/src/content/reach.rs exists so that neither peer owns the rule for a box of chunks around a point, yet MorkViewShape::room (core/src/replica.rs) restates both of its formulas in chunks and ChunkPos::chunks_in_world_around (core/src/world/coords.rs) counts the same box a third way. MAX_VIEW_METRES lives in core/src/content/server.rs yet bounds the client's view, the fog, the sim, interest and spawn_height_m. Three copies of one rule drift apart, and a bound borrowed for a height says nothing about why.

## Notes
From the second overarching review of 2026-12-08 (part 3, P9). reach.rs owns the chunk-unit functions and the bound; content converts metres and calls them; the replica calls them; spawn_height_m gets a bound of its own. With the server's extents if they nest (owner call: server-extents), and with the box's word (B-I7UWNYQ6KRCGTOBA).
