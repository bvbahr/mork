---
created: 2026-12-11
---

# B-EMEVXT7YPIUHKKVM A UI case's CPU budget fails an unmeasured suite run on a loaded build host

## Why
A suite run on the build host is not measured, yet a UI case's CPU budget still fails it there: on the merged review-36 answers (2026-12-11, the build host at load average about 30) client/tests/ui/garbage_flap.luau failed once under asan, its `ui` script interrupted after 6 ms of CPU; three reruns passed. A loaded build host then fails the suite on a figure it cannot judge.

## Notes
Log: merge-ans-test.log in the build host's build folder (regenerable, may be gone).
