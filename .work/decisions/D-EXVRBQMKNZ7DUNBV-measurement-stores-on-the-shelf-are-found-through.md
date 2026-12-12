---
status: accepted
date: 2026-12-12
read_if:
  - where scenario runs or size records are stored
  - setting MORK_SCENARIOS_STORE or MORK_SIZES_STORE
refs:
  - scripts/shelf.sh#shelf_store
---

# D-EXVRBQMKNZ7DUNBV Measurement stores on the shelf are found through dert shelf, the variable only overriding

## Context
Two stores of measurement records live on the project's dert shelf: scenario runs and the size trend. One was named by host config, the other found through `dert shelf`.

## Decision
Both are found through `dert shelf`, each in its own folder; the store's variable only overrides it, and must name an existing directory. With neither, both fail with the reason. The daily scenarios timer keeps setting its variable.

## Why
One way for both leaves no host config to keep in step with where dert puts the shelf (the owner's ruling, 2026-12-12, limits-set sheet). An override that is empty or names a missing folder is refused rather than created, so a typo cannot redirect records. The timer runs under `mise x`, where nothing says dert is on PATH, so it alone keeps the override.

## Consequences
TODO: what this makes easier, harder, or forbidden from now on.
