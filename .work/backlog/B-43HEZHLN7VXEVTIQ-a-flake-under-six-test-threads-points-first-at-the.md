---
created: 2026-12-12
---

# B-43HEZHLN7VXEVTIQ A flake under six test-threads points first at the allocation steady test, then walk, world, link and night

## Why
The suite profile runs six tests at once on the measuring host's four cores (`.config/nextest.toml`), so waits overlap and margins that held at one test per core are loaded more. No run failed at six, timing assertions included, but a flake in the suite now points first at the contention, in the review's order: the steady allocation test above all, then walk's same-inputs test, world's pushed-back test, link's join test and night. Per D-XZPKTZAKR3B25SHE a margin that flakes moves to measurement; it does not gain slack, and the thread count is not lowered to hide it.

## Notes
From task/suite-headroom's harvest (U-IXPNAXXWYP56L62F). Not a defect: a place to look first. B-ZLEIEQYW7GMNR3LV carries the edit scenario's side of it.
