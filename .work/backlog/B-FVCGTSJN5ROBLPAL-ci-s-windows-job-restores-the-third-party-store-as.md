---
created: 2026-12-09
---

# B-FVCGTSJN5ROBLPAL CI's windows job restores the third-party store as linux does

## Why
The windows job builds the same vendor objects cold on every run, minutes that the linux job saves from its cache.

## Notes
Restore the MORK_BUILD third-party store keyed as linux's is (.github/workflows/ci.yml); goes with B-WXOJH5O4LP5HKW5M, its rust-cache. From suite-lead-time's O2.
