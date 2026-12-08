---
date: 2026-12-08
read_if:
  - changing CI jobs or their timeouts
refs:
  - .github/workflows/ci.yml
---

# L-KOS7KNWLXVIYVDF3 A CI timeout set before runs exist goes stale as the job grows

## Observation
The 15-minute linux timeout, set before any run existed, came within 49 s of a green run (47976275533) once the job grew.

## Why it matters
A timeout under the real run kills green jobs; re-measure the timeouts, cold and warm, when the job grows. Each job's timeout is at least 1.5 times its slowest run of any kind and twice its slowest warm run, rounded up to the minute. The cold run sets a floor because a killed job saves no cache, so a timeout under the cold run would keep the job red on every rerun; the warm margin is there because runner speed alone swung warm runs 1.2 times on linux and 1.75 times on windows (task/ci-timeouts, 2026-12-08), and a timeout that kills a slow green run teaches re-running reds, as D-4DCUEZRCVRYPM5K4 says of budgets.
