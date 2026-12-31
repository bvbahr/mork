---
phase: initialize
parent: U-PCVPSGR2BQ3ZLP6E
owner:
  - BR
  - claude
created: 2026-12-31
success_criteria:
  - A press of C held lays the player down along the ground beneath them, on flat ground and on slopes of known angle, and a tap and flight keep their keys (D-Q444HUINPIEZKE4O)
  - A prone player crawls on both grounds, predicted by the client as the server steps it, and gets up only where there is room
  - 'Eyes, hit box and what the hordes see are the lying body''s: a hit lands on the body that is drawn, and a second player sees the same pose'
  - 'prone::bench: eight prone players crawl on rough ground among 256 hunters within the tick''s standing budget on the reference machine'
  - The owner has seen the pose in a picture and accepted it
---

# slice/prone

## Purpose
A player can lie down along the ground, crawl and get up, so that they can make themselves small and hard to see. It
is lane B's step B1 of the vehicles milestone, and the first stance beside standing.

## Scope
In: lying down, crawling and getting up on both grounds; the lying body along the slope, for the picture, hits, sight
and light; the key (C held); what a save keeps; `prone::bench`. On the owner's yes, zombies that crawl in after a player
(PLAN.md, step 7).

Out: crouch (only what must stay open for it); striking and aiming while lying (harm); swimming; making clips: the
missing ones are named in DESIGN.md, section 6.

## Context & constraints
- The base game stands on the ground of blocks and moves to the faceted one soon: it holds on both, and nothing is
  built that only the old one needs.
- The step is shared and replayed: the stance is entered by the step, never by a mode asked for (as climbing is).
- No byte free on the wire (L-ZAUYVHHOCIK5VDFF): mode and action take bits. The mode's third bit revises
  D-WVI7RZ4E2DOVIKAN.
- The worst siege stands at 7.5 to 7.8 of 8 ms on the reference machine: nothing may be added for each hunter.
- There is one lying pose for the player and no crawl clip, for player or zombie.
- Lying must not be a way to be safe: no hunter that can't lie may be taller than the gap a player can lie in.
- Beside it: harm (U-72XKQ56JVQXS6L3Q), the moving zombie (U-47SFLRCQGVHL33H7), air and sun (U-SIESWGBNCHR277AI).
  DESIGN.md ends with where they meet.

## Next
A review of DESIGN.md and PLAN.md, and the owner's answers to its three questions. Steps 1 and 2 need neither answer.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
