---
created: 2026-12-11
---

# B-3ODHKTMTDUC3GSKY measure-test's bundle-wait case waits through waitfor, not a fixed 10 s poll

## Why
The case polls 10 s for bundle.sh to reach its wait and failed once at load 17 before bundle.sh got there (task/size-trend); a fixed window under load is a flaky test.

## Notes
Wait on bundle.sh's wait line through waitfor, with no fixed window.
