---
created: 2026-12-04
---

# B-HFQL4VYHNZAJF3MU Allocation measurement by code owner, with live and peak bytes, and the allocation test's open readings

## Why
The allocation tests count by thread group (test-support's Group), so mork's own code on the network runtime counts with tokio's and quinn's heap, and nothing records a peak. B-7YKVF46JR7RUJEPJ's bound on the third-party heap can be set and held only once the two are told apart. The test built on the count has gaps of its own: a warm-up hides an allocation no one has traced, a floor check fails under host load with nothing changed, and a realloc's false dip can hide a small leak.

## Notes
Attribute by the owner of the code, not the thread; keep live and peak bytes per owner and per core instance. One rework of test-support's counting allocator and server/tests/allocation.rs. Merged from B-QRF752VLM37WXGMR, B-KAEJ64B5MGJGGSFG and the allocator half of B-RFY5V7LOMCFXGAT7.
- server/tests/allocation.rs measures after a warm-up because its first measured span grew the network heap by about 21 KB and made one 128-byte allocation that no one has traced. Trace them by call site and either explain them in the test or remove them, and the warm-up with them.
- The network-heap floor check (play_span: the least the network runtime held in each span of steady play, the spans' floors held to no growth) reads high under heavy host load on rob1 with no code change. Find whether quinn's buffers are still draining when a span is read under load, and bound the check by what the test owns once attribution is by owner; B-LCRKFUSRH743OFQ5 is the same shape for the world tests' wall-time bounds.
- The counting allocator's realloc subtracts then adds (test-support/src/lib.rs, realloc), so a reader can see a false dip: one fetch_add of the difference. The three-span growth rule (server/tests/allocation.rs) becomes a function with a test that it catches a rising series.
