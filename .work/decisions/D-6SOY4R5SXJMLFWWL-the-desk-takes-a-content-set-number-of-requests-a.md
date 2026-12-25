---
status: accepted
importance: structural
date: 2026-12-05
read_if:
  - you change the edit desk or what an edit costs the tick
  - you add a desk request kind, or change what a spawn's search costs
refs:
  - core/src/content/server.rs#ServerWorldContent
  - server/src/desk.rs#serve
  - server/src/sim/bashing.rs#break_due
  - server/tests/world.rs#desk_edits
  - server/tests/world.rs#desk_spawns
---

# D-6SOY4R5SXJMLFWWL The desk takes a content-set budget of edits a tick, a spawn weighing several, sized to the costliest edit

## Context
The desk let one tick take every waiting edit, and roof ticks reached 160 ms on rob1. An edit that first touches a chunk generates it on the sim thread, about 190 µs on rob1, the costliest edit there is.

## Decision
The desk takes requests a tick up to a budget in edits, `desk_requests_per_tick`, a content value, first in first out; the rest wait for the next tick. A request weighs one edit, except a mob spawn, which weighs the content value `desk_spawn_weight` (validated at load to lie within 1 and the budget). The desk takes requests while their weights fit and stops at the first that does not, so none is passed over. The sim serves the desk under one try-lock a tick, replying under that hold, so a tick takes only requests made before it began, and the sim never waits on the desk. A caller that waits for each reply before it asks again is therefore answered at most once a tick. One that asks edits ahead (`Server::ask_edit`) can have as many answered in a tick as the budget admits, so fairness between callers is by the order of their requests and not one each. Every request holds one of the desk's places until its reply is taken: the places are counted in requests outstanding, not in callers, and callers that together want more than there are, and take no reply meanwhile, wait for one another for ever. The base set's budget is 22, and a spawn weighs 21 of it. A tick of edits that each generate a fresh chunk may take 13 ms, a budget of its own (D-CBCY4M2MH23FPM7A).

It bounds the desk alone. What hunters break comes on top, up to an allowance of its own (`world.bash.breaks_per_tick`), and so do players' builds, so whoever sizes a tick's edits or its outbox adds the three. A tick with breaks in it keeps the 8 ms: the 13 are the desk's.

## Why
The tick budget holds whatever players do; a budget moves only where tick boundaries fall, so edit order, fairness and determinism are unchanged. A count cap treated a spawn as an edit, but a spawn's search for a standing place costs many edits, so a tick of failed spawns overran the tick on the reference machine. Weighting a spawn bounds the tick without a second limit, new memory, or fewer edits.

## Owner calls
- The owner chose to weight spawns in the cap over lowering the cap, a separate search budget, a cheaper search first, or leaving the shapes unjudged (2026-12-12, desk-spawn-cost). The owner accepted the measured base weight of 23, a spawn taking most of a tick's budget, over pursuing a cheaper search (2026-12-12, spawn-weight).
- The owner kept 24 edits a tick and allowed such a tick 13 ms, over taking 15 edits a tick or making them cheaper first (2026-12-22, desk-tick). Three runs then read 13.06 to 13.18 ms, and the owner kept the 13 and took 22 edits, over 14 ms (2026-12-22, desk-tick-2).
- The spawn's weight of 23 no longer fits a budget of 22. The lead set 21, which admits what 23 of 24 did, one spawn with one edit beside it.

## Recalibration
The weight is measured, not derived: the ratio of a failed spawn's cost to an edit's at the world scenario's search fixture on the reference machine suggests candidates, and the one kept is the one whose admitted stress shapes the scenario judges inside the tick budget. It holds for that fixture only and is no bound on every tick: a bound over every tick the desk admits would need every order of spawns, removals and state-dependent edits, so the scenario measures named shapes and says what they leave out. A failed search over the whole window is the dearest spawn the budget can admit many times over, which is why it sizes the weight; naming what is not covered keeps the figures from being read as a bound they are not. A cost outside the shapes needs a shape of its own before it is claimed held. Recalibrate it when the search, the fixture, the edit cost or the reference machine changes.

## Consequences
- A full tick of the dearest edits reads 8.2 to 8.3 ms on the reference machine and 12.2 to 12.5 at the p95 of the desk's edits and spawns together, 340 to 346 µs an edit (2026-12-22, a0f60f12). The 4.35 to 4.88 ms below were read while 92 of the scenario's 288 edits placed rock on rock, which the server skipped, and those were the dear ones: a chunk with ground in it costs about twice an open one to generate. The scenario now places what the generator does not put there, and times the edits apart from the spawns, whose ticks keep the 8 ms.
- Laying 4096 voxels takes 187 ticks, 6.2 s at 30 Hz.
- The 7.3 of 8 ms read on rob1 when the cap was set, and the up to 8.1 ms since on a loaded host, were read while the desk split a tick's requests over about three ticks, so they are not the cost of a tick the cap fills (B-5MJ655G37MPYXPNP). The cap is set from a measurement on a quiet reference machine under the CPU tick clock (owner, 2026-12-08), not from a loaded host's number: it was measured and held, 24 fresh chunks a tick reading tick busy [thread cpu] p50 4.35-4.42 ms, p99 4.86-4.88 ms, max 4.88 ms, mean 3.80 ms (wall p99 5.18-5.23 ms), 12 ticks, none missed, on the powersave governor (U-ADI4DBX237KTDC6O). A slower host or costlier generation wants a lower cap.
