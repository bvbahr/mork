---
created: 2026-12-08
---

# B-BCBM5NPZW5TPH7GH One word per thing in the small names: snapshot, incarnation, MIN_, _BYTES

## Why
Names that differ for one thing, or one name for two, make a reader stop and check whether two things are one; PILLARS asks for the same term for the same thing everywhere. These need no owner call.

## Notes
From the overarching review of 2026-12-08 (part 3, N7, N8, the window_frames half of N9, and the smaller items). One rename pass:
- An Actors datagram is a snapshot, the protocol's word: begin_frame and end_frame in capi/src/remotes.rs and server/src/sim.rs's comments say frame.
- The slot-reuse counter is the incarnation, as on the wire and in the server's table; the client's actor table and capi call it generation, which also names worldgen.
- content/ui.json's window_frames is a span of frames, not a window (for example budget_frames, with MAX_UI_WINDOW_FRAMES); MORK_UI_MAX_WINDOW_FRAMES against core's MAX_UI_WINDOW_FRAMES.
- LEAST_RATE, LEAST_RADIUS_METRES, LEAST_HEIGHT_METRES against MIN_OUTBOX and MIN_IDLE_TIMEOUT_MS.
- C buffer sizes end in _BYTES except REASON_CAPACITY, PATH_CAPACITY, SHOT_PATH_CAPACITY and STAT_CAPACITY.
- protocol::MAX_ACTORS is per datagram, beside MAX_SERVER_ACTORS and MAX_DRAWN_ACTORS.
- server/src/lane.rs says a client slot where everything else says a seat.
After slice/fit and slice/content merge, so their branches do not conflict.
