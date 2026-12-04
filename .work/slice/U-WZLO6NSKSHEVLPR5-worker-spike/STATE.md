---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-04
success_criteria:
  - Core workers write chunk and mesh output into client-owned session slots with per-slot state, variable-size output and cancellation on disconnect, with no core allocation after freeze
  - ASan, UBSan and TSan runs are clean, including cancellation mid-write
  - The pattern's costs are measured on rob1 and recorded as a decision
---

# slice/worker-spike

## Purpose
Retire the riskiest unknown under shared-world before streaming and meshing are built on it: how the core's workers write into memory the client owns. Spike code under spike/; only the decision and learnings carry on.

## Scope
In: a spike under `spike/workers/`, grown from `spike/stack`'s core and client: core workers fill client-owned slots with chunk-sized and mesh-sized output, per-slot state, variable-size output views, cancellation on disconnect; sanitizer runs; costs measured on rob1; the pattern recorded as a decision.
Out: real worldgen or meshing, networking beyond what disconnect needs, anything outside `spike/`.

## Context & constraints
Plan item 0 in the milestone's PLAN.md. Slices 3 and 4 build streaming and meshing on its answer. The client owns all memory and the core owns logic (D-WAITJHUJJGGWCIPM); nothing allocates after freeze.

### Origin
Promoted from backlog: B-PLICD25XCQC7W5OI Spike: core workers writing into client-owned session blocks

### Why
The boundary has only been exercised with the API thread writing into session blocks. The heavy work lives on the core's workers (D-WAITJHUJJGGWCIPM), so chunk and mesh output must land in client-owned slots with per-slot state, variable-size output views and cancellation on disconnect. Unproven until spiked.

### Notes
TODO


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
- 2026-12-04 initialized
- 2026-12-04 phase initialize → execute
