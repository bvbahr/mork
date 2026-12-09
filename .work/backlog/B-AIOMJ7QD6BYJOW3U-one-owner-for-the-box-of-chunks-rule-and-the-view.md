---
created: 2026-12-08
---

# B-AIOMJ7QD6BYJOW3U One owner for the box-of-chunks rule and the view distance's bound, and one word for the box

## Why
core/src/content/reach.rs exists so that neither peer owns the rule for a box of chunks around a point, yet MorkViewDistance::room (core/src/replica.rs) restates both of its formulas in chunks and ChunkPos::chunks_in_world_around (core/src/world/coords.rs) counts the same box a third way. WORLD_HEIGHT_METRES (core/src/world/coords.rs), the world's height, bounds the client's view distance, the fog, the sim and interest as well as spawn_height_m. Three copies of one rule drift apart, and a height borrowed as the bound of a reach says nothing about why. "Reach" also names two things: how far an actor breaks and places from its eyes (MorkHabitus::reach, MAX_REACH_METRES) and how far a box of chunks extends, and core/src/content/habitus.rs defines MAX_REACH_METRES = STEP_REACH_CHUNKS * CHUNK_EDGE_METRES, both meanings in one line, so a reader cannot tell which reach a name means.

## Notes
From the second overarching review of 2026-12-08 (part 3, P9 and N13). reach.rs owns the chunk-unit functions and the bound; content converts metres and calls them; the replica calls them; spawn_height_m gets a bound of its own. With the server's extents, which nest (owner, overarching-2 sheet: server-extents = nest; B-TGJ3WLXDKC3CF33B). One rename pass with the box's word. Merged from B-I7UWNYQ6KRCGTOBA.
- task/naming-calls (merged a334563): left: the box-of-chunks formulas still live in content/reach.rs, the replica and coords, and spawn_height_m borrows the same bound without a reason of its own.
- The box's word. Settled for the sim's box (owner, overarching-3 sheet, sim-hold-word = reach; D-WBK5FRXWG7ZVCJJW): the chunks the sim keeps around a player are the sim's reach (`sim_reach_chunks`), qualified, beside the actor's arm, which keeps "reach" (`MorkHabitus::reach`). Left: the other boxes called reach (reach.rs's `reach_chunks` and `chunks_in_reach`, `STEP_REACH_CHUNKS`, the local reach in MorkHabitus::validate_against_tick and look_from), and `MAX_REACH_METRES`'s line that ties the arm to a box. Suggested: extent, content's word for how far a box goes (`ExtentContent`), so reach.rs becomes extent.rs; the word this settles is added to D-WBK5FRXWG7ZVCJJW.
- Overarching review 7 (F6): the ceiling has two owners: ServerContent::validate (core/src/content/server.rs) bounds the sim's reach by WORLD_HEIGHT_METRES and then calls ExtentContent::validate, which bounds it again. ExtentContent::validate owns the shared ceiling; ServerContent::validate keeps only the sim's minima of 1 and the step's needs.
