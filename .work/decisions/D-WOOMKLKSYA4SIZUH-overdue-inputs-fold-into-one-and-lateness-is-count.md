---
status: accepted
importance: structural
date: 2026-12-05
read_if:
  - you change input queueing, the lead window or the late count
refs:
  - server/src/pilot.rs#Pilot::stall
  - server/src/sim.rs#input_room
---

# D-WOOMKLKSYA4SIZUH Overdue inputs fold into one, and lateness is counted on arrival

## Context
A stalled player cannot apply inputs, so its queue filled and refused a client that stamped within the lead window. Lateness judged when an input applied made every stall look like network lateness.

## Decision
Inputs apply in the order made, at their stamped tick. Overdue inputs fold into the newest overdue one, so they take one place, but one that builds keeps its own. The queue holds the lead window plus two, and as many more as the builds a client can predict at once. Lateness is counted when an input arrives.

## Why
A stall of any length must refuse nothing from a client that stamps within the lead, and the late count must measure the network, not the server's stalls. A link that held a player's inputs makes every build among them overdue at once, and a barricade placed in a hurry must not lose blocks to that.

## Consequences
- What is promised is a burst of the builds a client can predict. A client can send more than it has room to predict, and those can still be refused (B-SVMG73J5FYN2PMYR).
- A folded input never takes effect and is never acknowledged.
- The size assumes a client that stamps ticks in order; one that does not can be refused.
- An input that builds is an action: while its player steps, a newer input does not replace it, and one build applies a tick. A client that builds at every tick therefore never drains a late burst, and more jitter grows its backlog until it is refused; a player's clicks are far sparser, so only a scripted client meets this.
- One build applies a tick, so a burst of late builds delays the inputs behind it by as many ticks.
- Ladder actions share the room. More of them than the lead window plus two, waiting beside a full set of predicted builds, lose a build; the owner accepted that (2026-12-22), since giving each its own share brought worse faults. A build lost with a refused input is counted apart (`builds_refused`).
- A stalled player builds nothing, as the sim cannot see what it would build on: each input whose tick has come loses its build, which is counted (`builds_stalled`) and never retried, and then folds as an input that only walks does. A build whose tick comes after the stall is kept.
- What a key's press or hold fires, taking hold of a ladder or letting go, travels as a build does and follows both rules: it keeps its place and its tick, and a stall drops and counts it (D-OEGZ4WQCFBBA256A).
