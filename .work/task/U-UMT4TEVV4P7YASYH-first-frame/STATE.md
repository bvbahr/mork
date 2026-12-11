---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The scenarios judge launch-to-first-frame against 3 s as a budget entry, recorded and compared run to run
  - Launch-to-first-frame is split into its phases on the reference machine across at least three judged runs
  - The split is on a sheet for the owner, with a recommendation checked against the code
  - mise run check and mise run test pass
---

# task/first-frame

## Purpose
The client takes 4.33 to 4.40 s from launch to its first frame against the 3 s D-CBCY4M2MH23FPM7A sets, which no budget entry judges; the owner wants it judged and its time split before deciding (sheet scenario-breaches, first-frame: judge-and-find).

## Scope
In:
- A `first-frame` budget in `tools/harness/trials.json`, judged on the unsynced frame part, read from the client's `launch-to-first-frame` mark.
- Every client mark kept as a figure of its drawn part, so the store compares each phase run to run.
- Marks for the phases the client did not yet time: process start to main, the settings load, sokol's window and context, the scene's build.
- Three judged runs of `scenarios` on the reference machine, and the phase split from them.
- The owner's sheet: fix a phase, move the budget, or accept.

Out:
- Shortening any phase: the owner's call on the sheet comes first.
- The budget's number, the owner's in D-CBCY4M2MH23FPM7A.
- The other breaches of the scenario-breaches sheet (join, system.max), units of their own.

## Context & constraints
- D-CBCY4M2MH23FPM7A: client to its first frame within 3 s, counted from a cold GPU as a player meets it, the GPU's wake started at launch beside the rest of startup.
- L-QJRSJPSAI3AV32QW: the reference machine's Radeon suspends after about 5 s idle; a cold GL context takes about 4.25 s, a warm one 0.11 s.
- The client already printed `launch-to-init`, the content's marks, `launch-to-init-end` and `launch-to-first-frame` (frames.sh requires each); the harness read only `connect-to-playable`.
- A span timed once a run is shown in the comparison, never flagged (store.rs `compared_as`), as the join is.
- Measured runs go through the gate and are void under load (D-V5L3RY3OGNJDL3DT); a deploy runs alone in its checkout.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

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
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
