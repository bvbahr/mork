---
status: accepted
importance: structural
date: 2026-12-22
read_if:
  - you change how other actors are eased, or think of predicting them
  - you change which actors a client is told of every tick, or draw the item in a hand
refs:
  - server/src/actors.rs#Interest
  - content/local/server.ts
---

# D-RCY6ZJRXVPRCO5TQ Clients predict no zombies on a slow link, and the hand waits for the server

## Context
On a slow link a player's own steps and builds are shown at once, and every other body and the item in the hand when the server's word arrives. Whether to widen what a client predicts was to be decided once, from measurements, by a rule and bounds set before any run (task widen's design; the owner's four answers of 2026-12-22 came before the runs too).

## Decision
- No client predicts zombies, and D-ZCXI4AUT53R6AEKI stands: clients ease other actors toward the server's word, except where one is placed there at once (D-KCYC5KS6ADOPLJ67) or carried on at the velocity it was told (D-HKFKA4OYWIGSJOTG), neither of which predicts what it will do.
- None of the nine ways tried is enough: today's goal or the last velocity carried on to the moment judged, each eased as today, twice as fast or not at all with 16 others told every tick; and today's goal eased those three ways with 20 told. The bound was that at most 1 close pursuer in 20 (a hunter within 5 m, a frame) is misplaced: missing, or shown more than 0.35 m to the side or 0.6 m above or below where a player's act meets it.
- An item in the own hand changes when the server confirms it and not at the key, however long that takes: the owner's ruling, against the recommendation, so that a switch the server has not confirmed is never shown.

## Why
- The misplaced are mostly those told seldom. Told every tick, 1.0 to 1.7 % were misplaced as shown today; told in turn, once in 15 ticks, 39 to 45 %. That more frequent words would mend it is a hypothesis: the two groups also differ in distance and in what they were doing, and no run changed the interval alone.
- Easing has its share: without it the same recordings give 8.5 to 9.8 % in place of 11.0 to 13.1.
- Of the nine, 20 told every tick with no easing came nearest, 6.0 to 6.6 %. Today is 11.0 to 13.1 %.
- Predicting from the last velocity, eased as today, was no better (10.9 to 13.6 %), and just after a hunter started, stopped or turned its farthest misplacement grew in every window: 1.6 to 2.0 m, 1.9 to 2.4 and 2.0 to 3.5.
- A client was to predict from no more than it is told already (places, velocities, facing, kind, mode, the blocks it holds and the players' paths), so that what the secret seed drives stays underivable (D-FM5HROUS7T3JWQNK). A prediction taken up later keeps to that.

## Consequences
- What the server tells was the next thing to try, and it was enough: a shorter interval for close hunters past the 16, and players near the client's player ranked before hunters, brought the misplaced close pursuers under the bound without any prediction (D-PLHL4VJV6T22U665).
- 20 told every tick is the most today's tick of 1536 bytes holds with every one of 256 actors kept told (257 slots, against 313 with 16).
- The other player was told in turn for most of these fights, and was misplaced in 69 to 74 % of the frames; told every tick, with 20 told, it was still misplaced in 37 to 54 % of 466 to 488 frames a window. With 16 told it was so in too few frames to say (78, none and 22).
- The figures hold for a scripted fight on level ground, 24 hunters a player, on a link of 50 ms and 2 % loss each way. Rough ground was not measured.
