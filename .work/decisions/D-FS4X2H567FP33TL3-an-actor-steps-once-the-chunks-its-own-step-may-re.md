---
status: accepted
importance: structural
date: 2026-12-29
read_if:
  - you change residency, the sim's reach or actor stepping
  - content or a test places mobs near a player and expects them to move
  - 'you change what a step can read: movement''s bounds, a kind''s habitus, the longest ramp'
  - something acts on a stepped player and reads the ground round it
refs:
  - server/src/sim.rs#step_held
  - core/src/movement/facets/reach.rs#step_chunks
  - core/src/predict.rs#holds_faceted_box
  - server/src/residency.rs#holds_around
  - core/src/content/habitus.rs#STEP_REACH_CHUNKS
  - server/src/sim.rs#step_mob
  - core/src/world/slope/reach.rs#StepBox
supersedes:
  - D-7ZSMOGYIDFXYGOEJ
---

# D-FS4X2H567FP33TL3 An actor steps once the chunks its own step may read are held, and the client guesses by the same rule

## Context
An actor must not move through ground the sim cannot see, and a chunk not yet held reads as solid. Ground is held only around players. D-7ZSMOGYIDFXYGOEJ gave a mob the box its own step reads and left a player all 27 chunks round it. The client guesses a step on the new ground as soon as the chunks that step may read are there, so at the edge of what was loaded it walked on where the server waited. Two drivers at 20 m/s beside players who came back waited 6 % of their ticks, and on none of them was a chunk missing that their step reads.

## Decision
On the new ground a player is stepped once the chunks its step may read are held. One function in the core names them, for the server's step and for the client's guess. A tick at which a build of the player's is due waits for the 27 round it, and so does every step on the old ground.

A mob is as it was: it steps while the box its own step can read is wanted and held, wanted when each chunk of it lies within the sim's reach of some player, by position alone, so that ground an earlier visitor left over wants nothing. Otherwise it takes no full step and perceives nothing new: it is told, and is neither despawned for that nor given ground of its own. (Folding is another rule and takes such a mob away: by its distance from every player and a wait, never by whether it was stepped.) It is the reduced tier's, which moves it over the world's own ground (the owner, 2026-12-22, horde-tick, far-zombies-ground = real-ground): it walks between places already cleared, goes on with its wander or towards the last place it knew of its target, forgets a target that is gone or unseen for too long, goes over edges and falls. A mob that lacks a full step for ground on its way is counted apart from one that is not wanted; neither count says that it stood still, and neither takes in one that falls. A box that is wanted and held is needed for a full step and is not enough: a mob that is new, restored or back from the reduced tier must first pass a check that its body overlaps nothing solid and that something bears it. With a block in its body it stands and is asked again later, and with nothing under it it falls. One that falls is the reduced tier's until it lands, also when its box is held again first.

## Why
Stepping against a missing chunk would trap or misplace a walker in ways that depend on load timing. Letting it step where nothing is held would need generation on the tick, or steps against a world the sim lacks. Waiting for more than the step reads buys nothing and is felt: the actor stands in plain sight, or a driver is pulled back. With one function for both sides the server's rule and the client's cannot drift apart. A build reaches past the step's box at a chunk's face and would be denied there as not held, so its tick waits for more. A higher cap on loads was weighed instead and only moves the point at which fast players halt. The old ground keeps the ring: its box counts ramps (D-QZISIUP3SJF32466), and it goes.

## Consequences
- A player may be stepped with some of the 27 chunks round it missing, so nothing that acts on a stepped player may take them for held: sight takes such ground for opaque, and light for unknown.
- Server and client still differ in three cases, each on the side of the client not guessing or of a short pull back: a build's tick with one of the 27 missing, the client's look at the place after the step, and a missing column of standing plants, for which only the client waits.
- The sim's vertical reach must exceed one chunk, or walkers are stalled at every vertical chunk edge whatever the load rate; content refuses less.
- The sim's reach is larger than what a step waits for, so it loads ground ahead of walkers.
- Who outruns the loads themselves still halts: eight at 20 m/s wait about a quarter of their ticks.
- Distance alone does not say whether a placed mob takes full steps: one within the reach across but far above or below does not. Such a horde ticks cheaply, so a measured one shows that its mobs were stepped in full.
- A mob that was not stepped at a look holds no sight of that player until the next.
- The box holds what moving reads, and nothing more. Whatever acts on an obstruction, as a bash does, first tells a known block from ground that is not there.
- Opening ramps widens a mob's box, and a mob that could see a player must still be wanted then: 2.5 m across and 1 m above come off for runs of 5 cells.
- Moving mobs beyond every player's reach is the horde's reduced tier, not residency's.
