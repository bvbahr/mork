---
created: 2026-12-11
needs: owner
---

# B-MXZFW26YZ7RGIIEP How a store on the shelf is found: dert shelf for both, or host config for both

## Why
Two ways of one thing: the scenarios store is named by host config (MORK_SCENARIOS_STORE, nothing kept when unset), the size trend's found through `dert shelf` (MORK_SIZES_STORE overriding, failing when neither names one). One way for both is the owner's call.

## Notes
Options: (a) both through `dert shelf`, each in its folder, the variable only an override (recommended: no host config to keep in step with where dert puts the shelf); (b) both named by host config, failing when unset. For the next owner sheet (task/size-trend).
- On the owner's sheet drive-calls/2026-12-11-limits-set (shelf-store).
