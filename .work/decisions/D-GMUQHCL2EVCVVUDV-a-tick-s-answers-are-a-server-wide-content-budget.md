---
status: accepted
date: 2026-12-08
read_if:
  - you change how many chunk answers the sim starts in a tick, or how they are shared among clients
  - a join slows down, or a tick spikes, when many clients ask for chunks at once
refs:
  - server/src/sim.rs#take_all_asks
  - core/src/content/server.rs#answers_per_tick
---

# D-GMUQHCL2EVCVVUDV A tick's answers are a server-wide content budget, shared among seated clients in the tick's order

## Context
Raising a client's answer slots (capacity.answers_in_flight) let eight clients joining at once start thousands of answers in one tick, and the tick went over its 8 ms (D-CBCY4M2MH23FPM7A): each answer's dispatch is microseconds of sim CPU on rob1 (L-5CVFCGR2T44F2Q76). A cap per client fixed the tick but slowed a lone player's join, which then could not use the room the others left.

## Decision
The answers the sim may start in a tick are one server-wide budget, world.answers_per_tick in server content. Every seated client first gets an equal part of it; what is left is shared out again, round after round and in the tick's rotating order, in equal parts among the clients that spent all of theirs and want more, until none is left or none wants more. Content holds the budget between the player capacity and the queue depth, so every part is at least one answer. What a client lets go of is applied whatever is left of its part.

## Why
A server-wide budget bounds the tick's cost whatever the number of clients, which a per-client cap does only at full occupancy. Sharing equal parts first keeps one greedy joiner from starving the others; passing what is unused on, round after round, lets a lone player, or one joining among idle ones, use the whole budget as far as its answer slots allow, so a join is as fast alone as the slots make it. The rotating order is the sim's existing fairness (D-NQZOY45L24TQMRQ7), so no client is always first to the remainder. Let-go is never held back by the budget, since it frees room rather than spending it.

## Consequences
The budget, not the answer slots, now bounds how fast eight simultaneous joins fill: the owner kept it at its shipped value after fit's runs (2026-12-07). A client's answer slots still bound it alone (D-6DMUI2ZACVTNRVOB). The sharing is pinned by the sim's unit test, and a join among idle seated players by a world test.
