---
created: 2026-12-08
---

# B-AIOMJ7QD6BYJOW3U One owner for the box-of-chunks rule and the view distance's bound

## Why
core/src/content/reach.rs exists so that neither peer owns the rule for a box of chunks around a point, yet MorkViewDistance::room (core/src/replica.rs) restates both of its formulas in chunks and ChunkPos::chunks_in_world_around (core/src/world/coords.rs) counts the same box a third way. WORLD_HEIGHT_METRES (core/src/world/coords.rs), the world's height, bounds the client's view distance, the fog, the sim and interest as well as spawn_height_m. Three copies of one rule drift apart, and a height borrowed as the bound of a reach says nothing about why.

## Notes
From the second overarching review of 2026-12-08 (part 3, P9). reach.rs owns the chunk-unit functions and the bound; content converts metres and calls them; the replica calls them; spawn_height_m gets a bound of its own. With the server's extents, which nest (owner, overarching-2 sheet: server-extents = nest; B-TGJ3WLXDKC3CF33B), and with the box's word (B-I7UWNYQ6KRCGTOBA).
- task/naming-calls (merged a334563): ExtentContent::check now bounds every extent content states (view distances, the sim's reach, interest) by WORLD_HEIGHT_METRES in one place; left: the box-of-chunks formulas still live in content/reach.rs, the replica and coords, and spawn_height_m borrows the same bound without a reason of its own.
