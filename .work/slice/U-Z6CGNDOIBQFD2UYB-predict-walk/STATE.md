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
In: portable shared step, RTT-based input stamps, own walk and flight against replica voxels, server-authoritative replay and resets, correction evidence and impaired play.
Out: remote or mob prediction, new movement modes or teleport controls, save changes, predicted edits, denial and rollback (shared-world slice 9).

## Context & constraints
After persist in the frontier order. The server steps from a reliable ordered input stream; the client hears quantised post-step actors unreliably. Preserve the actor floor, single heard clock, local mouse facing, server grants, character re-entry rules and frozen blocks. DESIGN.md covers the boundaries; PLAN.md orders tracer, hardening and acceptance.

### Origin
Promoted from backlog: B-WCS5BNFSZN6HY5B6 Before prediction: portable step maths and inputs stamped by latency

### Why
Prediction (slice 8) replays the server's step on the client, so the step must give the same result on every host and inputs must arrive when they are needed.

### Notes
- Movement and heading use the platform's sin, cos and hypot, which may differ between hosts and compilers.
- The client stamps each input for the tick after the last it heard; stamping by measured latency would keep inputs early under a slow link.
- The client already shows its own facing ahead of the server's echo: the walk keeps it and takes the server's only once, at the join (client/src/walk.h#Walk). Prediction generalises that, and must also take the server's facing when the server sets it (teleport, respawn) (overarching review 33, finding 1).


## Next
Verify the design revisions independently, then open PLAN task 1 as one playable tracer merge. The only open experiment input gates task 3, not implementation:
- [Owner sheet](http://10.11.1.21:8765/_/s/invtepbk4i) `prediction-latency`: is 100 ms round trip or each way? Recommend `rtt-100`, 50 ms added per sender and 2% loss per direction, matching a nearby server. `each-way-100` adds 200 ms round trip. Record the answer before acceptance; the owner judges feel on the measured build.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
- [ ] decision: Why replay needs a post-step held intent and an explicit placement generation rather than acknowledgement age, actor incarnation or a distance threshold.
- [ ] decision: Why input lead covers the round trip from the heard clock and correction compares the same horizon without smoothing through collision. Revisit L-A7M3MVIYH64DNZCV and D-HR6SQVUPUB32GVK5 on delivery.
- [ ] perf: Design bounds replay, session storage and wire growth. No code measured yet; verify frozen footprints, high-water, correction coverage, bandwidth, client frame and server tick in PLAN tasks 1–3.

## Log
- 2026-12-13 initialized
- 2026-12-13 phase initialize → execute
- 2026-12-13 DESIGN and tracer-first PLAN drafted from direction-review-persist recommendation 1; both latency presets specified, acceptance pending the existing sheet.
- 2026-12-13 Revised DESIGN and PLAN after review: collision readiness, atomic generation change, preserved click targets, portable maths oracle, explicit bounds, six tracer commits, moving coverage and a separate drawn frame-walk measurement. No new owner call.
- 2026-12-13 design reviewed (revise first, then proceed: mork.predict-walk-design-rereview.01M9R4KDQQMEMZ6MYGTWZ8RM3W.5.md) and merged; task 1 waits for the coder's quota
