---
created: 2026-12-12
---

# B-62PXOWNZGE7B342B Separate viewer timing overruns from a stalled view opening

## Why
world::viewer took 21.9 s against 19.8 s in CI 48979337212 and passed on rerun. Separately, severe load reproduced a view-open hang guard failure. Those symptoms need not share a cause.

## Notes
- task/flake-hunt at 541c804e, six threads and 100 spinners: all four attempts hit the 60 s guard with 6,175–9,477 of 14,157 chunks. Check progress and worker availability under load against an unloaded run. Do not widen the guard or reduce concurrency.
