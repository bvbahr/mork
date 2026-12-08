---
created: 2026-12-09
priority: '2'
---

# B-P4VGVR7UAOKN7D52 The core names each timing and the clock it is read on; the client's report asks

## Why
client/src/report.c#timing_name and #timing_clock hold the 19 timings' names and clocks by hand, and
client/src/platform.c#THREAD_CPU_CLOCK copies core/src/thread_cpu.rs#CLOCK; the server writes "wall" as literals.
A clock change in the core (B-3NCM2M2I7ER7NRNT) would leave the client's report naming the old clock, with
nothing failing. Whoever reads a client report beside a server report, or writes a client on the C API, needs
the core's word for both.

## Notes
- D-GFA2WEPZTFD5MWA7, step 1 of platform-facts-once's DESIGN.md.
- A call that needs no core, as mork_core_load_settings needs none:
  - mork_core_timing_info(code, *MorkTimingInfo) writes the name and the clock as MorkText fields
    (capi/src/settings.rs#MorkText);
  - BadArgument for a code that names none, as capi/src/state.rs#timing_summary answers.
- The count of codes is a header constant asserted against MorkTiming::ALL, as MORK_DECLINE_TEXTS is
  (capi/src/settings.rs); report.c loops to it in place of its nullptr sentinel.
- The clock texts are core constants: thread_cpu::CLOCK per target, a wall constant beside it, and gpu timer.
  server/src/stats.rs and server/tests/support/mod.rs print the wall constant in place of their literals.
- report.c keeps its line format and loses timing_name, timing_clock and THREAD_CPU_CLOCK.
- scripts/frames.sh and scripts/ui-screen.sh keep their own lists of the names they read, pinned by their runs.
- Takes over B-3NCM2M2I7ER7NRNT's label note (from B-SPP6YLLTA6QMKTXC). It lands before or with B-3NCM's clock
  moves, so that those moves are a change to one Rust file.
- It changes the C API, so it waits for task/api-version-bumps (the digest, owner-approved 2026-12-09) to land.
- D-NBONQOCRU2UWE2FN, when this lands:
  - its last sentence, from "Rust and C each read the system…" to its end, becomes: "Rust and C each read the
    clock through their own platform layer, a forced copy (D-GFA2WEPZTFD5MWA7); each report takes the
    clock's label from the core, the server from thread_cpu, the client through mork_core_timing_info";
  - capi/src/ffi.rs#mork_core_timing_info joins its refs.
