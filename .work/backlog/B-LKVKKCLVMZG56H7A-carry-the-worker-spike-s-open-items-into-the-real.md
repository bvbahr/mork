---
created: 2026-12-04
---

# B-LKVKKCLVMZG56H7A Carry the worker spike's open items into the real core

## Why
The worker spike's reviews left items that matter once the pattern moves into the real core, not in the spike.

## Notes
Thread spawn failure aborts instead of init returning an error after joining started workers; the allocation phase is one global a second in-process core would overwrite; a C-facing function takes a Rust enum by value; QueueFull is dead while queue capacity equals slot count; the Release stores on cancel and on Queued synchronise with nothing; finish types the worker but not the slot, so a per-job token consumed by finish would close double-finish from safe code; the ring argument should state its FIFO, one-job-per-worker premise; shutdown docs should list the calls still answered; the early-close test control can flake past 5 ms of worker descheduling; a Miri run of the state machine would back the aliasing claim.
