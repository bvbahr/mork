---
created: 2026-12-09
priority: '3'
---

# B-BHQ6BVU74DQABYTX A content run puts a set in place only once it is validated, and two runs in one checkout wait for each other

## Why
mork-content rewrites each set's folder in place and validates it after, so a set that fails validation stays, marked, and answers content_dir. A second run in the same checkout removes files under a reader: the first run's validation, bundle.sh's copy, or assets_unpack reading the base set. mork-assets unpack already holds a lock for two callers in one checkout (D-6APLHSJFZUOZ2F3A); content, called on the same lines just before it, has none.

## Notes
- From overarching review 17. Older than content-sets, whose prune only added the comment at tools/content/src/lib.rs (compile_sets) claiming a tolerance write lacks.
- Do it as unpack.rs does: make the set beside its place, validate it there, rename it in; hold an exclusive lock on <out>.lock across the run. Keeping a folder that already holds exactly these files spares readers on an unchanged checkout.
- Failures today are loud (validation, cp or load fails), and the reach is one checkout.
- scripts/build.sh clears its variant folder and identities the same way: decide here whether two builds of one checkout at once are supported, and say so in env.sh.
- Tests: a set that fails validation leaves no folder content_dir answers; two runs at once leave every set whole.
