---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - the scenarios store and the size trend's store are both found through dert shelf, each in its folder, the variable only overriding
  - both fail with the reason when neither dert nor the variable names a store; the daily timer keeps setting MORK_SCENARIOS_STORE
  - check and the scripts' tests pass
---

# task/shelf-store

## Purpose
Keep measured runs and size records on the same project's shelf without silently dropping runs when host config is absent.

## Scope
In: store lookup, diagnostics, usage and measurement glue tests.
Out: store formats, timer behaviour, host config and budgets.

## Context & constraints
The daily service still requires an explicit scenarios store because `mise x` may not put dert on PATH.

### Origin
Promoted from backlog: B-MXZFW26YZ7RGIIEP How a store on the shelf is found: dert shelf for both, or host config for both

### Why
Two ways of one thing: the scenarios store is named by host config (MORK_SCENARIOS_STORE, nothing kept when unset), the size trend's found through `dert shelf` (MORK_SIZES_STORE overriding, failing when neither names one). One way for both is the owner's call.

### Notes
Options: (a) both through `dert shelf`, each in its folder, the variable only an override (recommended: no host config to keep in step with where dert puts the shelf); (b) both named by host config, failing when unset. For the next owner sheet (task/size-trend).
- On the owner's sheet drive-calls/2026-12-11-limits-set (shelf-store).
- Owner, 2026-12-12, limits-set sheet (shelf-store): dert-shelf. Both stores are found through dert shelf, each in its folder, the variable only overriding; both fail with the reason when neither dert nor the variable names a store. The daily scenarios timer keeps setting MORK_SCENARIOS_STORE, as the service runs under mise x and nothing says dert is on its PATH there, so the host's config still has to give it. Ready to pick up.


## Next
All three criteria hold. Lead: CI, review and integration; include the measurement glue step in the counted suite run (AGENTS.md, Adding a test 5).

## Evidence
1. `scripts/shelf.sh#shelf_store` resolves the override first, else `dert shelf` from this checkout. `scripts/measure-test.sh` shadows dert on PATH: pin looks under `scenarios/`, archives land under `sizes/`, and each override selects a different store.
2. With no override and an empty shelf answer both callers fail naming dert and their variable. `scripts/scenarios-daily.sh` still requires `MORK_SCENARIOS_STORE` before starting and passes it through to deploy; only its comment changed.
3. [Check and measurement glue log](http://10.11.1.21:8765/_/s/qlnfrjg2sl): `env -u MORK_OUT mise run check` passed all stages in 18 of 60 s; `scripts/measure-test.sh` passed with the checkout's dev harness.

## Harvest
- [ ] decision: the owner's limits-set ruling above replaces config-only lookup for scenarios; the timer still requires the override because its PATH need not include dert.
- perf: no game performance surface; lookup runs on the build host outside measurements, and an override skips dert. No game benchmark needed or performance gap left.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 phase execute → finalize: shared lookup, both callers tested, check passed.
