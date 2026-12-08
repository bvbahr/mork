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
A timeout under the real run kills green jobs; re-measure the timeouts, cold and warm, when the job grows.
