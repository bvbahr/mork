---
created: 2026-12-04
---

# B-MJXYMMPZ5WW6ZBPA Asset cache consumers use the verified bytes, never reopen the path

## Why
tools/assets checks a download's digest, and a later consumer that reopens the cached path after the check opens a window for a swapped file.

## Notes
The case exists: tools/assets/src/unpack.rs#unpack hands tar `cache.path_of(file)`, a cached path reopened after fetch verified the bytes in another call. Unpack the verified bytes (take the bytes ensure returns), or verify what tar reads.
