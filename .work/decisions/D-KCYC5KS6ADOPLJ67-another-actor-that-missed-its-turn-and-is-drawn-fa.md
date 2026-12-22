---
status: accepted
date: 2026-12-22
read_if:
  - you change how other actors are eased or placed on the client
  - you change how often the server tells of an actor
refs:
  - capi/src/remotes.rs#goal
  - core/src/told.rs#floor_interval
---

# D-KCYC5KS6ADOPLJ67 Another actor that missed its turn and is drawn far off is placed at once, judged on the word that ends the silence

## Context
TODO: the forces and constraints that made a decision necessary.

## Decision
TODO: one or two sentences of intent. Point at the code through `refs`; do not describe it.

## Why
The server tells of actors on the floor of the told set only once each floor interval (15 ticks), so an actor whose words are lost walks metres unseen, and easing to its next word showed a slide nobody made. A limit on speed over the time since the last word cannot catch it: the longer the silence, the farther it allows. A missed turn does show it: two floor intervals or more between two words. Past `snap_m` of client content the body then goes at once to where easing would have taken it.

A missed turn is not one interval passed: words carry the numbers of their periods, and the server numbers a period it skips, so punctual words lie a little more than one interval apart.

The silence is not remembered past the word that ends it. Remembering it until the body caught up was built and dropped: in stop-and-go motion a body eased toward its goal need never come within a tolerance, and an ordinary move later jumped. So a late word followed at once by the punctual one is still eased (B-CZQEKSOLQAD3G7FQ).

## Consequences
TODO: what this makes easier, harder, or forbidden from now on.
