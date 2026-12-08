---
created: 2026-12-08
---

# B-BCBM5NPZW5TPH7GH One word per thing in the small names: snapshot, incarnation, entry key, MIN_, _BYTES

## Why
Names that differ for one thing, or one name for two, make a reader stop and check whether two things are one; PILLARS asks for the same term for the same thing everywhere. These need no owner call.

## Notes
From the overarching reviews of 2026-12-08 (the first's part 3, N7, N8, the window_frames half of N9, and the smaller items; the second's N12). One rename pass:
- An Actors datagram is a snapshot, the protocol's word: begin_frame and end_frame in capi/src/remotes.rs and server/src/sim.rs's comments say frame.
- The slot-reuse counter is the incarnation, as on the wire and in the server's table; the client's actor table and capi call it generation, which also names worldgen. D-JVZKFAZKHJMQBQBJ and B-DB445PHF25GQVI2G say "generational handle" and are edited with the rename.
- An entry's key is pack:name and its name the part after the colon (core/src/content/mod.rs#entry_key, content/lib/pack.libsonnet), but BlocksContent::id(name), in_id_order, WorldContent::names and RolesContent call the whole key a name (core/src/content/blocks.rs, worldgen.rs), as D-KXNRJ3JUHPPXMNEZ's "sorted name" does. One rule numbers blocks and kinds, yet blocks get an id (MorkBlockId) and kinds a number (core/src/content/actors.rs): one of the two words. MAX_KEY_BYTES is public where "key" is also the player's keypair (MORK_KEY_TEXT_BYTES): MAX_ENTRY_KEY_BYTES.
- The UI content's window_frames (content/local/ui.libsonnet) is a span of frames, not a window (for example budget_frames, with MAX_UI_WINDOW_FRAMES); MORK_UI_MAX_WINDOW_FRAMES against core's MAX_UI_WINDOW_FRAMES.
- LEAST_RATE, LEAST_RADIUS_METRES, LEAST_HEIGHT_METRES against MIN_OUTBOX and MIN_IDLE_TIMEOUT_MS.
- C buffer sizes end in _BYTES except REASON_CAPACITY, PATH_CAPACITY, SHOT_PATH_CAPACITY and STAT_CAPACITY.
- protocol::MAX_ACTORS is per datagram, beside MAX_SERVER_ACTORS and MAX_DRAWN_ACTORS.
- server/src/lane.rs says a client slot where everything else says a seat.
Ready: slice/fit and slice/content are on main; begin_frame, window_frames, the LEAST_ names and PATH_CAPACITY are all still there. MAX_BODY_METRES (core/src/content/habitus.rs) is the last of the old word body: habitus.
- The words already called, and the verb rule, are D-WBK5FRXWG7ZVCJJW; a word this item settles is added there (overarching review 3, R3-A1).
