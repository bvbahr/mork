---
created: 2026-12-04
---

# B-HFQL4VYHNZAJF3MU Allocation measurement by code owner, with live and peak bytes, and the allocation test's open readings

## Why
The allocation tests count by thread group (test-support's Group), so the network-worker live and peak readings include mork's own code alongside tokio and quinn, and frees are charged where they run rather than to the allocating owner. The stalled-answer scenario checks the network-worker peak's rise against a content threshold, but attributing that rise to the third-party heap requires telling the owners apart. The test built on the count has gaps of its own: a warm-up hides an allocation no one has traced, the network heap's floor is a printed figure no event orders, and a realloc's false dip can hide a small leak.

## Notes
Attribute by the owner of the code, not the thread; keep live and peak bytes per owner and per core instance. One rework of the counting: mork-heap's process totals (heap/src/lib.rs), test-support's groups and threads on top of them (test-support/src/lib.rs), and server/tests/allocation.rs. Merged from B-QRF752VLM37WXGMR, B-KAEJ64B5MGJGGSFG and the allocator half of B-RFY5V7LOMCFXGAT7.
- server/tests/allocation.rs measures after a warm-up because its first measured span grew the network heap by about 21 KB and made one 128-byte allocation that no one has traced. Trace them by call site and either explain them in the test or remove them, and the warm-up with them.
- The network heap's floor over steady play (play_span) is reported as `allocation.steady.network_floor_rise`, no longer asserted, since no event orders quinn's frees (D-NQZOY45L24TQMRQ7). With attribution by owner, the part of it mork's own code holds can be asserted again on the thread that frees it.
- The process counter's realloc still subtracts then adds (heap/src/lib.rs, realloc), so a reader of the live bytes can see a false dip: one fetch_add of the difference. The thread-group counter already applies the difference in one change (test-support/src/lib.rs, record_allocation).
- perf: mork-heap's counters cost some 24 ns an allocation and its free on one thread (heap::bench, build host), uncontended; its process totals are four adjacent atomics, likely one cache line, that every allocating thread writes, and the net runtime's threads, which allocate most in play, contend on it. That cost is unmeasured; measure it with this rework (slice/perf-hud).
