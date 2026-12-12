---
phase: execute
parent: U-ZNOMEY6DKQTPHO2G
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - Each of the three failures seen 2026-12-12 (steady allocation 60 s wait, link join, world lossy-link edit lost) has a named cause, shown by evidence
  - A real defect is fixed with a test that fails without the fix; a margin that flakes moves to measurement per D-XZPKTZAKR3B25SHE, with no added slack and no fewer threads
  - check passes, and the suite passes on deb19 under the measure lock
---

# task/flake-hunt

## Purpose
Find what the three test failures seen on 2026-12-12 under six test-threads are: a real defect or a loaded margin

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-43HEZHLN7VXEVTIQ A flake under six test-threads points first at the allocation steady test, then walk, world, link and night

### Why
The suite profile runs six tests at once on the measuring host's four cores (`.config/nextest.toml`), so waits overlap and margins that held at one test per core are loaded more. No run failed at six, timing assertions included, but a flake in the suite now points first at the contention, in the review's order: the steady allocation test above all, then walk's same-inputs test, world's pushed-back test, link's join test and night. Per D-XZPKTZAKR3B25SHE a margin that flakes moves to measurement; it does not gain slack, and the thread count is not lowered to hide it.

### Notes
From task/suite-headroom's harvest (U-IXPNAXXWYP56L62F). Not a defect: a place to look first. B-ZLEIEQYW7GMNR3LV carries the edit scenario's side of it.
- 2026-12-12, observed: on the loaded build host (load about 44) task/devtools-keys-reserved's suite failed steady_ticks_allocate_nothing_on_the_sim_and_generation_threads twice (SIGABRT at its 60 s wait) and link's a_client_joins_hears_the_ticks_and_leaves_cleanly once; CI run 48975320822 failed world's clients_agree_on_every_chunk_after_edits_on_a_lossy_link ("no edit was lost on a link that loses a fifth", server/tests/world.rs:287). Each passed alone, and the counted run on deb19 passed (141 of 151 s). The change touched only content key validation.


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
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
