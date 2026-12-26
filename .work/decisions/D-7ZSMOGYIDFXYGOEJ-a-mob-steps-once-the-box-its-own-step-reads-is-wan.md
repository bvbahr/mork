---
status: accepted
importance: structural
date: 2026-12-22
read_if:
  - you change residency, the sim's reach or actor stepping
  - content or a test places mobs near a player and expects them to move
  - 'you change what a step can read: movement''s bounds, a kind''s habitus, the longest ramp'
refs:
  - server/src/residency.rs#holds_around
  - core/src/content/habitus.rs#STEP_REACH_CHUNKS
  - server/src/sim.rs#step_mob
  - core/src/world/slope/reach.rs#StepBox
supersedes:
  - D-4CXQJOFPTWSCCYRH
---

# D-7ZSMOGYIDFXYGOEJ A mob steps once the box its own step reads is wanted and held, a player once the ring around it is

## Context
An actor must not move through ground the sim cannot see, and a chunk not yet held reads as solid. Ground is held only around players. Until now every actor waited for all 27 chunks about its own, which is sure only within a chunk's edge of a player, so a zombie could stand frozen 8 m from a player whose own ground was all there.

## Decision
A player steps only while its chunk and every neighbour within the step reach are held. A mob steps while the box its own step can read is wanted and held: wanted when each chunk of it lies within the sim's reach of some player, by position alone, so that ground an earlier visitor left over wants nothing. The box is the kind's, from the shared movement's own bounds and the content's longest ramp. Otherwise it takes no full step and perceives nothing new: it is told, and is neither despawned for that nor given ground of its own. (Folding is another rule and takes such a mob away: by its distance from every player and a wait, never by whether it was stepped.) It is the reduced tier's, which moves it over the world's own ground (the owner, 2026-12-22, horde-tick, far-zombies-ground = real-ground): it walks between places already cleared, goes on with its wander or towards the last place it knew of its target, forgets a target that is gone or unseen for too long, goes over edges and falls. A mob that lacks a full step for ground on its way is counted apart from one that is not wanted; neither count says that it stood still, and neither takes in one that falls. A box that is wanted and held is needed for a full step and is not enough: a mob that is new, restored or back from the reduced tier must first pass a check that its body overlaps nothing solid and that something bears it. With a block in its body it stands and is asked again later, and with nothing under it it falls. One that falls is the reduced tier's until it lands, also when its box is held again first.

## Why
Stepping against a missing chunk would trap or misplace a walker in ways that depend on load timing. Letting it step where nothing is held would need generation on the tick, or steps against a world the sim lacks. A mob gets the narrower box because its ring is not centred on a player's: waiting for all of it left mobs in plain sight standing. A player keeps the ring, which its own reach always takes in, and which the ramp cap is counted against (D-QZISIUP3SJF32466).

## Consequences
- The sim's vertical reach must exceed one chunk, or walkers are stalled at every vertical chunk edge whatever the load rate; content refuses less.
- The sim's reach is larger than what a step waits for, so it loads ground ahead of walkers.
- Distance alone does not say whether a placed mob takes full steps: one within the reach across but far above or below does not. Such a horde ticks cheaply, so a measured one shows that its mobs were stepped in full.
- A mob that was not stepped at a look holds no sight of that player until the next.
- The box holds what moving reads, and nothing more. A stepped mob may have ground beside it that is not held: sight takes it for opaque, and a hunter asked what is in its way may be told of it as of a solid block. So whatever acts on an obstruction, as a bash does, first tells a known block from ground that is not there.
- Opening ramps widens a mob's box, and a mob that could see a player must still be wanted then: 2.5 m across and 1 m above come off for runs of 5 cells.
- Moving mobs beyond every player's reach is the horde's reduced tier, not residency's.
