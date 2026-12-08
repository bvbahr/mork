---
created: 2026-12-08
---

# B-OIULOP34DF5BCNLK The assets cache's tests leave their folders in the temp folder

## Why
Something leaves mork-assets-hit-* folders in the temp folder after the suite: the assets cache's tests (tools/assets/src/cache.rs, scratch) clear their folder before a test, never after.

## Notes
Remove the scratch folder when the test ends, pass or fail (a guard that removes it on drop).
