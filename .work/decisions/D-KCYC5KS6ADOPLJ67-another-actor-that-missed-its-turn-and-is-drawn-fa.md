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
An actor on the floor of the told set is told of once each floor interval (15 ticks). When words are lost it walks metres unseen, and easing to its next word showed a slide nobody made: the owner saw one of about 5 m in the horde demo.

## Decision
A body whose actor missed a turn, and which is drawn more than content's `snap_m` from where the word that ends the silence puts it, goes there at once. This stands beside the older rule that a teleport, a step longer than the actor can have moved, is placed whether or not a turn was missed. Every other word is eased, however far it is.

## Why
A limit on speed over the time since the last word cannot catch it: the longer the silence, the farther it allows. A missed turn does show it: two floor intervals or more between two words.

A missed turn is not one interval passed: words carry the numbers of their periods, and the server numbers a period it skips, so punctual words lie a little more than one interval apart.

The silence is not remembered past the word that ends it. Remembering it until the body caught up was built and dropped: in stop-and-go motion a body eased toward its goal need never come within a tolerance, and an ordinary move later jumped.

## Consequences
A change of the floor interval moves what counts as a missed turn. A distant player who walks jumps after one lost word at 3 m, as a flier does at any setting that stops the zombies' slide. A late word followed at once by the punctual one is still eased (B-CZQEKSOLQAD3G7FQ).
