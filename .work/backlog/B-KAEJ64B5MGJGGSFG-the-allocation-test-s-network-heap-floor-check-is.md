---
created: 2026-12-07
---

# B-KAEJ64B5MGJGGSFG The allocation test's network-heap floor check is flaky under heavy host load

## Why
It fails under load on rob1 with nothing changed.

## Notes
server/tests/allocation.rs takes the least the network runtime held in each span of steady play (play_span) and holds the spans' floors to no growth; under heavy host load a later floor reads high with no code change. Find whether quinn's buffers are still draining when a span is read under load, and bound the check by what the test owns; B-LCRKFUSRH743OFQ5 is the same shape for the world tests' wall-time bounds.
