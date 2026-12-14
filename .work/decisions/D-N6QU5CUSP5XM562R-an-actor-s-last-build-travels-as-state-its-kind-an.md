---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you add an actor action that others see, or change the actor record
  - you lengthen an action clip
refs:
  - core/src/protocol.rs#LastBuild
  - core/src/actors/doll.rs#action
---

# D-N6QU5CUSP5XM562R An actor's last build travels as state: its kind and a saturating age in ticks, which plays nothing

## Context
Others must see a player break and place (slice/avatar step 5). D-X64KZJS6PXJEYSZI makes versioned state the truth and events only hints, so a strike carried as an event would be lost with a dropped datagram or never seen by a client that joins mid-strike.

## Decision
The actor record carries the player's last build as state: which kind it was and how many ticks ago it landed, in a u16 that saturates. Each client poses the strike from that age, so every client shows the same moment of it, and one that joins late or misses a delta still lands on the right frame. A saturated age means only "long past" and plays nothing. The own actor's strike, played from the click (D-XBNNKJR7UBBUIRZK), is cut when the frame's header says its input was applied or refused and its last build shows no landing at or after the input's tick.

## Why
State converges where events can be lost: the age lets every client derive the same frame of the strike from whatever record it holds, with no catch-up message, and costs bytes only in the record already sent.

## Consequences
No action clip may outlast the age the record can tell at the fastest tick rate the build allows, or it would be cut off mid-play; a doll whose clip does is refused at load rather than cut. The record grew by 3 bytes, and the bandwidth this costs is measured in task/action's evidence.
The own actor is the exception on its own client: its strike plays from the click and the echo of its last build is not played (D-XBNNKJR7UBBUIRZK), so "the same moment" holds there only for other actors' strikes.
