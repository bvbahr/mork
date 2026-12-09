---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - Both clients compare the C API digest through a call that takes no header-defined struct, before any layout-dependent call (settings_load included)
  - A test shows a digest mismatch stops startup before the library writes anything
  - scripts/header.sh's generated comment says a client whose header carries a different digest gets DigestMismatch, and the generated header is regenerated
  - CI (ci.yml linux and windows) green on the branch
---

# task/digest-first

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-5SCMLIFP22EKLQDG Check the C API digest before the first layout-dependent call

### Why
A mismatched client and library must fail closed (PILLARS, D-MCHY5XMDLE43RFHO), but the digest is first compared at mork_core_footprint, after settings_load (client/src/launch.c) has already had the library write a MorkSettings laid out by the library's header into storage sized by the client's. Both clients load settings first (headless_main.c, window_main.c).

### Notes
- Overarching review 8, finding 1.
- Give the C API a digest check that takes no header-defined struct (a scalar), called before the first layout-dependent call; both clients call it first, and a test shows a mismatch stops startup before anything is written.
- Same pass: scripts/header.sh's generated comment says a client built against another header gets DigestMismatch; make it 'a client whose header carries a different digest' (review 8, finding 2).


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
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
