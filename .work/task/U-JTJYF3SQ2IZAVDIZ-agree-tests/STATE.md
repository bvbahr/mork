---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - Every pair of files that must agree is listed, each pointing at the test that says so; a pair with no test gets one
  - PILLARS.md's promise points at the list; attribution stays with the moddable milestone, recorded there
  - mise run check and the suite pass
---

# task/agree-tests

## Purpose
Make the zero-drift promise reviewable: name the checks and close the gaps where an edit on one side could silently pass.

## Scope
In: Cross-file agreements in the checkout, including the build, harness, UI, content and peer boundaries.
Out: Ordinary compiler-checked references and implementing attribution (milestone/moddable).

## Context & constraints
Prefer a shared source or the check exercising the actual consumer. Keep new checkout tests in the Rust suite and run check and test serially (L-BZNCOJTZ6AWDXIY5).

### Origin
Promoted from backlog: B-73CXCEED3A3KJ7MM Give two PILLARS promises a mechanism

### Why
PILLARS.md says "where two files must agree, a test says so" and that mod changes are attributed, but no test enforces the first in general and nothing attributes a change yet.

### Notes
Attribution belongs to the moddable milestone with content overlays (D-AMIDXHPWYNKEHYTE). For the first, list the pairs that must agree and point each at its test.


## Next
Check the renderer layouts, index the agreements and run both gates.
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
- `mise run doctor` passed including cargo-nextest, tsc and the Node types, previously absent. The three targeted nextest tests in `tools/harness/tests/checkout.rs` and `suite_times.rs` passed (mise pins and target, CI tasks, world selectors).
- milestone/moddable Scope names attribution and D-AMIDXHPWYNKEHYTE.
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
- perf: No shipped runtime change. New Rust tests use the checkout and local mise configuration, no downloads or server; no timing claim.
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 Traced generated and shared sources; tied setup, CI and nextest to their consumers and recorded attribution with overlays.
