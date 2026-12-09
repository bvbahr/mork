---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - DESIGN.md holds the friction's evidence from this repo's history (git log, records, CI runs), its root cause, 2-4 options with their cost and what each removes, and one recommendation
  - a Fable review of DESIGN.md's findings and recommendation is answered in it
  - the owner's call is on a dert sheet and recorded; follow-up work is backlog items or units
---

# task/suite-lead-time

## Purpose
Stack retrospective, friction 4: a whole suite run builds content, unpacks assets and compiles the Rust tests before the first test, about 2.5 minutes. Measure where the lead time goes, locally and on CI, and find what can be cached, skipped or overlapped without weakening what the suite proves.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
Now: O1 (one release build environment), then O2 right after; world-test built only when a deploy asks.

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
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 owner (sheet 2026-12-09-suite-lead-time): when=o1-now-o2-next; world-test=deploy-only (the release world-test leaves the suite's build; a deploy builds it, and a stale copy fails loudly)
