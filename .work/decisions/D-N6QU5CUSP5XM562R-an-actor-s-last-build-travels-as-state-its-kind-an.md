---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you add an actor action that others see, or change the actor record
  - you lengthen an action clip
refs:
  - core/src/protocol.rs#LastDeed
  - core/src/actors/doll.rs#action
---

# D-N6QU5CUSP5XM562R An actor's last deed travels as state: its kind and a saturating age in ticks, which plays nothing

## Context
Others must see a player break and place (slice/avatar step 5), and a zombie swing at the block it is about to hit (slice/bashing step 3). D-X64KZJS6PXJEYSZI makes versioned state the truth and events only hints, so a strike carried as an event would be lost with a dropped datagram or never seen by a client that joins mid-strike.

## Decision
The actor record carries the last thing an actor did that others see as state: a build, or a mob's swing at a block, and how many ticks ago the build landed or the swing began, in a u16 that saturates. Each client poses the strike from that age, so every client shows the same moment of it, and one that joins late or misses a delta still lands on the right frame. A saturated age means only "long past" and plays nothing. The own actor's strike is the exception (D-XBNNKJR7UBBUIRZK).

## Why
State converges where events can be lost: the age lets every client derive the same frame of the strike from whatever record it holds, with no catch-up message, and costs bytes only in the record already sent.

A swing is aged from its start and not from its hit, because the hit comes a wind-up later: told only then, the swing would be seen after the block it broke was gone.

## Consequences
No action clip may outlast the age the record can tell at the fastest tick rate the build allows, or it would be cut off mid-play; a doll or a mob whose clip does is refused at load rather than cut. A swing is told before anyone knows whether it hits, so a hunter that turns away mid-swing is seen to hit nothing. The record grew by 3 bytes, and the bandwidth this costs is measured in task/action's evidence.
The own actor is the exception on its own client: its strike plays from the click and the echo of its last build is not played (D-XBNNKJR7UBBUIRZK), so "the same moment" holds there only for other actors' strikes.
