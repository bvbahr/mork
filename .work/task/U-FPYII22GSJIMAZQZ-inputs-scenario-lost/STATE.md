---
phase: finalize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - The cause is shown with evidence (repro or reasoning from the code), and fixed at its cause, not by loosening the assert
  - The test passes repeatedly (a local loop of the one test, e.g. 200 runs)
  - CI green on the branch
---

# task/inputs-scenario-lost

## Purpose
Main's CI 47954214473 at 08a1954 (after merging task/datagram-ceiling onto identity's follow-ups) failed one test: scenarios inputs::inputs_out_of_order_or_far_ahead_are_judged_one_by_one_and_the_session_goes_on, sessions_ended_lost was 1, expected 0 (server/tests/scenarios/inputs.rs:130). It passed on both branches' runs. Find whether it is the merge (e.g. the 1150-byte datagram ceiling against the hostile client's transport) or a race (e.g. the hostile client's connection closing before the stats are read), and fix the cause.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- A race in the test, not the merge: the hostile InputWriter dropped at the end of block_on closes without a Bye, which the server counts as lost (session.rs ~228); on main 1 of 200 runs failed (nextest --stress-count 200), a 200 ms pause before the stats read failed 5 of 5. Fix 6e4dec6: the block returns the stats read while the client is held; 200 of 200 pass, and 5 of 5 under the pause. No other lost-session assert has the race (walk, handshake, identity, link, world). The datagram ceiling is not involved: every client takes DATAGRAM frames up to quinn's 65535. CI 47956753741 green. Merged.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 phase execute → finalize
