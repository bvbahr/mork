---
created: 2026-12-08
---

# B-I7UWNYQ6KRCGTOBA Reach is the actor's arm; a box of chunks takes another word

## Why
"reach" names two things: how far an actor breaks and places from its eyes (MorkHabitus::reach, MAX_REACH_METRES), and how far a box of chunks extends (core/src/content/reach.rs, reach_chunks, chunks_in_reach, sim_reach_chunks, STEP_REACH_CHUNKS, the local reach in check_for_tick and look_from). core/src/content/habitus.rs defines MAX_REACH_METRES = STEP_REACH_CHUNKS * CHUNK_EDGE_METRES, both meanings in one line. A reader cannot tell which reach a name means.

## Notes
From the second overarching review of 2026-12-08 (part 3, N13). The arm keeps "reach", the content-facing word; the box takes "extent" or "span" (reach.rs renamed with it). One rename pass with B-AIOMJ7QD6BYJOW3U if both are taken up together.
