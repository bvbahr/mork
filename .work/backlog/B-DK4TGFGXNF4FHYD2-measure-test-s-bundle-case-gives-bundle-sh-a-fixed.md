---
created: 2026-12-11
---

# B-DK4TGFGXNF4FHYD2 measure-test's bundle case gives bundle.sh a fixed 10 s to reach its wait

## Why
scripts/measure-test.sh's `bundled` gives bundle.sh a fixed 10 s to reach its wait on the build lock, then lets the lock go either way. On the build host under load (2026-12-11, load average 31) bundle.sh had not reached it in time, so the case failed with the right refusal but no waiting line. A bound on time is a guess at the machine's speed; the case should wait on bundle.sh reaching its wait.

## Notes
Log: merge-ans-test3.log in the build host's build folder (regenerable, may be gone).
- Failed again at load 17 in task/size-trend. Wait on bundle.sh's wait line through waitfor, with no fixed window.
