---
created: 2026-12-11
---

# B-MXZFW26YZ7RGIIEP How a store on the shelf is found: dert shelf for both, or host config for both

## Why
Two ways of one thing: the scenarios store is named by host config (MORK_SCENARIOS_STORE, nothing kept when unset), the size trend's found through `dert shelf` (MORK_SIZES_STORE overriding, failing when neither names one). One way for both is the owner's call.

## Notes
Options: (a) both through `dert shelf`, each in its folder, the variable only an override (recommended: no host config to keep in step with where dert puts the shelf); (b) both named by host config, failing when unset. For the next owner sheet (task/size-trend).
- On the owner's sheet drive-calls/2026-12-11-limits-set (shelf-store).
- Owner, 2026-12-12, limits-set sheet (shelf-store): dert-shelf. Both stores are found through dert shelf, each in its folder, the variable only overriding; both fail with the reason when neither dert nor the variable names a store. The daily scenarios timer keeps setting MORK_SCENARIOS_STORE, as the service runs under mise x and nothing says dert is on its PATH there, so the host's config still has to give it. Ready to pick up.
