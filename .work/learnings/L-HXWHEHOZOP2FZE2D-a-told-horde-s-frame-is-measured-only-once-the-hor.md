---
date: 2026-12-27
read_if:
  - adding or reading a frame run of a horde the server tells
refs:
  - tools/harness/src/frame_gates.rs#drawn_lit
  - server/src/sim/arms_length.rs#BEFORE_THE_JOIN
---

# L-HXWHEHOZOP2FZE2D A told horde's frame is measured only once the horde has come: hold it until the join, and gate on its arrival

## Observation
TODO: what was discovered, as a cue (where to look via `refs`), not a description of the code.

## Why it matters
On rob1 the server runs about 135 ticks before the client has started and its player joined. Zombies with the shipped pauses wandered off and turned away in that time and never saw the player: of 248 at most 208 came, and the frame was cheaper than the one the bench is for, with nothing in the run saying so. The first series of the bench at arm's length was void for it, and the earlier 7.71 ms on the new ground is probably of such a horde.

So a bench of a horde the server tells holds the zombies until the player has come (long first pauses, in its own set only), and its gate counts them: nine in ten within 3 m in a tenth of the window's frames. One frame of arrival is not enough, since a p99 leaves a hundredth of the frames out and could be of the approach alone (the review's finding). A server test with 135 ticks before the join holds the same without a GPU.
