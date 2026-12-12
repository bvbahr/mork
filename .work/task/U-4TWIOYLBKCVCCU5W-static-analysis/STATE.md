---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - 'The sim''s determinism has a check: clippy disallowed-methods/types keep wall-clock time, unseeded RNG and other nondeterministic sources out of the sim code (D-276Z5EFVMZJ73CIW), with any allowed use named and justified'
  - clang-tidy runs on the client C in mise run check with a curated check set, and check stays within its 60 s budget on gpc21; if it cannot fit, it runs as a separate task the owner is told of
  - Existing findings are fixed or each suppression is justified; mise run check, the suite and CI pass
---

# task/static-analysis

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-6XWLL7VQ4ZOYB7SF Static analysis the foundation left out

### Why
D-EXHBTKQYWWCHTYMC names clang-tidy for the client, and the sim's determinism (D-276Z5EFVMZJ73CIW) has no check that keeps wall-clock time and unseeded RNG out of it.

### Notes
clang-tidy in mise-tasks/check within its budget; a crate-level clippy disallowed-methods list for the sim crate when it exists.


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
