---
created: 2026-12-04
---

# B-MJXYMMPZ5WW6ZBPA Asset cache consumers use the verified bytes, never reopen the path

## Why
tools/assets checks a download's digest, and a later consumer that reopens the cached path after the check opens a window for a swapped file.

## Notes
For the first slice that reads assets at run time: take the bytes ensure returns.
