---
created: 2026-12-08
---

# B-SPP6YLLTA6QMKTXC One owner for the thread CPU clock's label

## Why
TODO: the need or problem, and who has it.

## Notes
- Overarching review 5, finding 2. core/src/thread_cpu.rs's CLOCK and client/src/platform.c's THREAD_CPU_CLOCK hold the same labels by hand; server/src/stats.rs and client/src/report.c print them. PILLARS: where two files must agree, a test says so. The client takes the label from the core (a C API call or a header constant per target), or a test compares the two; D-NBONQOCRU2UWE2FN then names that test or call.
