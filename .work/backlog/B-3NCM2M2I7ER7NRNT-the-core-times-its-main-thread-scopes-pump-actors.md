---
created: 2026-12-08
priority: '3'
---

# B-3NCM2M2I7ER7NRNT The core times its main-thread scopes (pump, actors' pump) on the thread's CPU, as the tick is, and owns the clock's label

## Why
The client's pump and actors' pump are timed on wall time, while D-NBONQOCRU2UWE2FN has main-thread scopes count the thread's CPU, so a pump figure on a loaded or throttled host reads the scheduler, not the code; and the clock's label is kept twice by hand, so the client's and the server's reports can name different clocks for one measurement. Whoever judges a pump against D-CBCY4M2MH23FPM7A's 3 ms reads them.

## Notes
- Performance work (overarching review 5, finding 1). D-NBONQOCRU2UWE2FN says main-thread scopes count the thread's CPU time, but capi/src/timings.rs's Pump and ActorsPump are wall (capi/src/state.rs#pump, #pump_actors time them with Instant::now()), and server/tests/world.rs's PUMP_P99_LIMIT holds that wall time. core/src/thread_cpu.rs#used now exists; record both from it, wall beside only where a use is named; PUMP_P99_LIMIT follows. EditShown is a latency and stays wall.
- Merged from B-SPP6YLLTA6QMKTXC (overarching review 5, finding 2): core/src/thread_cpu.rs's CLOCK and client/src/platform.c's THREAD_CPU_CLOCK hold the same labels by hand; server/src/stats.rs and client/src/report.c print them. PILLARS: where two files must agree, a test says so. The client takes the label from the core (a C API call or a header constant per target), or a test compares the two; D-NBONQOCRU2UWE2FN then names that test or call.
- Widened 2026-12-09 (platform-facts-once's call 2, Fable-checked; follows from D-NBONQOCRU2UWE2FN's why and D-CBCY4M2MH23FPM7A): the worker job durations worker-job, mesh-job and column-job are timed on the worker thread's CPU too; worker-latency stays wall. Their doc comments in capi/src/timings.rs name the clock; state what the worker path does when thread_cpu::used answers None. Windows' GetThreadTimes is tick-coarse, as D-NBON accepts.
