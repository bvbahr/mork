---
created: 2026-12-08
---

# B-WXOJH5O4LP5HKW5M The windows job's rust-cache covers little of the cross build

## Why
TODO: the need or problem, and who has it.

## Notes
perf. A cold cross-build (185 s, run 47986580723) was no slower than warm ones (142-248 s). Find what rust-cache restores there and whether the cross target's build is in it.
