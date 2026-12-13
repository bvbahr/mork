---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-13
success_criteria:
  - Own walking is predicted against real voxel collision and reconciled to the server's authority, with bounded input history, reset on join and on an authoritative relocation
  - The step gives the same result on every host the game targets (portable maths), proven by a cross-host or bit-exact test
  - Inputs are stamped by measured latency without a second sky clock (D-GYSU6IRHWRKW2AAF)
  - Under the owner's impairment (sheet question prediction-latency) correction frequency and magnitude are measured
  - The owner judges the feel in play
---

# slice/predict-walk

## Purpose
Own movement predicted on the client against voxel collision and reconciled to the server (shared-world PLAN slice 8), so walking feels immediate over a real link.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-WCS5BNFSZN6HY5B6 Before prediction: portable step maths and inputs stamped by latency

### Why
Prediction (slice 8) replays the server's step on the client, so the step must give the same result on every host and inputs must arrive when they are needed.

### Notes
- Movement and heading use the platform's sin, cos and hypot, which may differ between hosts and compilers.
- The client stamps each input for the tick after the last it heard; stamping by measured latency would keep inputs early under a slow link.
- The client already shows its own facing ahead of the server's echo: the walk keeps it and takes the server's only once, at the join (client/src/walk.h#Walk). Prediction generalises that, and must also take the server's facing when the server sets it (teleport, respawn) (overarching review 33, finding 1).


## Next
Design (astra) from the direction review of 2026-12-13 (mork.direction-review-persist.01M9R133RXC32MP89RSW7D5AXM.6.md, recommendation 1); the acceptance impairment waits on sheet question prediction-latency (/opt/coding/share/mork/drive-calls/2026-12-13-owner-calls/).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-13 initialized
- 2026-12-13 phase initialize → execute
