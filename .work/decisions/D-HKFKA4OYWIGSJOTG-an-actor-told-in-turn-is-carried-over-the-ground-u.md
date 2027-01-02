---
status: accepted
importance: structural
date: 2026-12-26
read_if:
  - you change how other actors are carried or eased on the client
  - you change the floor interval
refs:
  - capi/src/remotes.rs#goal
  - core/src/told.rs#floor_interval
  - core/src/actors/table.rs#advance_figure
---

# D-HKFKA4OYWIGSJOTG An actor told in turn is carried over the ground until its next turn is due, and no longer

## Context
Most of a horde is told of once each floor interval (15 ticks). The client carried each actor on for half of that time and eased it toward the end of the carry, so a walking zombie nearly stood and then hurried, twice a second, while its legs kept walking: 0.06 to 3.01 times its speed, with the legs up to half a metre away from the body.

## Decision
- An actor told in turn is carried at its told velocity until its next turn is due, and through the frame that begins before then. There it stops. It is not carried longer to bridge a late word.
- The way it is carried is asked of the ground the client holds, a part at a time as the carry comes to it: a wall stops it, a step is walked up, an edge is fallen off. This predicts nothing of what the zombie will do (D-RCY6ZJRXVPRCO5TQ stands), and a body far off after a missed turn is still placed at once (D-KCYC5KS6ADOPLJ67).
- Ground that changes under a way already asked is asked again only when a block is put down. A part of the way that a new block fills counts as passed when the ground lets the drawn body travel from where it is to a later clear part, never by which way the actor walks.

## Why
- Two ticks more of carry would bridge nearly every late word on a busy host, but take a body that stops on such a word past the way it walks in one interval. On the reference machine words are at most 21 ms late, and 0.04 % of the walking frames stand for one, so the longer carry buys nothing seen.
- Without the ground a carry of a whole interval draws bodies up to a metre inside walls, and under slopes and steps.
- Asking the whole way at once put its cost in the frame that brings the words. In parts it is spread over the frames between them.
- Looking back at every changed chunk cost most of a millisecond in a client that walks, as chunks arrive all the time; an arriving chunk or a broken block never puts ground in a body's way.
- A test of what is ahead by the direction of the walk missed a body drawn off its line, which then walked into the new block, and one by each axis drew back a body that had a block put behind it.

## Consequences
- A walker's cost at the 99th percentile is 0.13 ms a frame over what it was with 256 near, and the frame in which a block is put down some 0.5 ms more. The owner took both. On the new ground the 0.13 ms is some 0.08 on level ground, 0.16 where all 256 walk uphill, and 0.27 where that slope is dug up as well; the owner took those too (2027-01-02), as a round of making it cheaper had been done and what is left is under a hundredth of a frame.
- A zombie that stops is seen to go on for up to one interval's way and to come back. At 0.9 m/s that is up to 0.460 m where 0.450 was meant, as the last frame is carried whole; the owner took that too, and a frame now and then that stands because it begins at the carry's very end.
- The told speed is not the way a body is drawn going, so a mob's legs go by the drawn way: along their own heading where the figure can turn its legs, over the whole ground where it can't. While they went by the told speed, a body that stood for a late word had its feet slide on, by up to 164 mm at 3.0 m/s with a word 35 ms late.
- What is left of a body's gap to its carried way is closed straight across, more slowly than before. One drawn far off its line can pass through a pillar beside the way: a third as often as before, but deeper in single courses. It waits in the backlog until it is known how often a horde shows it.
- A change of the floor interval changes how far a stopped body overshoots.
