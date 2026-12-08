---
created: 2026-12-04
---

# B-LKVKKCLVMZG56H7A The core's worker pool: a failed spawn, unpaired Release stores, and a finish that can run twice

## Why
The worker pattern moved from the spike into the core with three of the spike reviews' points still true: a worker thread that cannot start aborts the process instead of init returning an error the client can report; Release stores that may pair with nothing suggest an ordering the code does not rely on, so a reader cannot tell which ordering matters; and safe code can finish one job twice, which would publish a slot's state after the client took its block back.

## Notes
From the worker spike's reviews, checked against the core on 2026-12-09 (backlog curation); the spike's other points (QueueFull, the allocation-phase global) have no counterpart in the core and are dropped.
- core/src/workers.rs#spawn `.expect`s the thread's start; init should instead return an error, after joining the workers already started.
- core/src/session.rs stores Queued and cancel with Release (the ticket's state and cancel flags) which the spike's review found synchronise with nothing; confirm that in the core, then say what each pairs with, or relax it.
- core/src/session.rs#finish takes the task and outcome but no per-job token, so a token consumed by finish would close a double finish from safe code.
