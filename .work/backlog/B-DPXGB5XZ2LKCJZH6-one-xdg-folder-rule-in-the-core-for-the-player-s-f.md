---
created: 2026-12-09
priority: '3'
---

# B-DPXGB5XZ2LKCJZH6 One XDG folder rule in the core, for the player's folder and the asset cache

## Why
The XDG rule that a relative path in the variable is ignored is written twice, and the copies disagree:
client/src/platform.c#folder_in ignores a relative XDG_DATA_HOME, and tools/assets/src/cache.rs#default_root
accepts a relative XDG_CACHE_HOME. Whoever sets an odd environment gets two behaviours from one project.

## Notes
- D-GFA2WEPZTFD5MWA7, step 3 of platform-facts-once's DESIGN.md. It follows step 2, which moves the
  player folder's rule into the core.
- One helper in mork-core, which tools/assets already depends on, serves both.
- It changes the C API only if step 2 has not landed. If it lands after step 2, it needs no version bump. Either
  way it is ordered after task/api-version-bumps (the digest, owner-approved 2026-12-09).
