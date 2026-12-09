---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - the core names each timing and the clock it is read on, over the C API; the client's report asks instead of holding its own table
  - the client's thread-CPU clock and the server's 'wall' come from the core's one definition
  - a test fails if a timing has no name or clock
  - CI green
---

# task/timing-names

## Purpose
The core alone names each timing and the clock it is read on; the client's report and the server's stats ask it
rather than hold copies that can drift.

## Scope
In: a core definition of the timing names and clock texts; mork_core_timing_info over the C API; report.c,
platform.c's THREAD_CPU_CLOCK and the server's "wall" literals replaced by the core's word; a test that every
timing has a name and a clock.
Out: moving any clock (B-3NCM2M2I7ER7NRNT); scripts/frames.sh and scripts/ui-screen.sh's own name lists.

## Context & constraints
Follows the C API's rules (D-4SQBHPR4NLSROU5T, D-WAITJHUJJGGWCIPM) and the header digest (D-MCHY5XMDLE43RFHO).

### Origin
Promoted from backlog: B-P4VGVR7UAOKN7D52 The core names each timing and the clock it is read on; the client's report asks

### Why
client/src/report.c#timing_name and #timing_clock hold the 19 timings' names and clocks by hand, and
client/src/platform.c#THREAD_CPU_CLOCK copies core/src/thread_cpu.rs#CLOCK; the server writes "wall" as literals.
A clock change in the core (B-3NCM2M2I7ER7NRNT) would leave the client's report naming the old clock, with
nothing failing. Whoever reads a client report beside a server report, or writes a client on the C API, needs
the core's word for both.

### Notes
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
- D-NBONQOCRU2UWE2FN already names this item for the label (overarching review 7); when it lands, capi/src/ffi.rs#mork_core_timing_info joins its refs.


## Next
The lead's review and merge; Harvest lines for D-NBON and D-GFA.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: `mork_core_timing_info(code, *MorkTimingInfo)` (capi/src/ffi.rs) needs no core and writes
  `MorkTiming::name` and `MorkTiming::clock` (capi/src/timings.rs) as `MorkText`s; a code that names none or a null
  `out` is BadArgument, `out` untouched. `MORK_TIMINGS` is the header's count, held to `MorkTiming::ALL` by its type.
  client/src/report.c loops to `MORK_TIMINGS` and prints the core's texts; `timing_name` and `timing_clock` are gone.
  The report's lines are unchanged (same names, same clocks).
- Criterion 2: client/src/platform.c#THREAD_CPU_CLOCK is gone; the client prints `thread_cpu::CLOCK` through the call.
  `clock::WALL` (core/src/clock.rs) replaces the "wall" literals in server/src/stats.rs and
  server/tests/support/mod.rs#tick_busy; `MorkTiming::clock` answers from the same constants.
- Criterion 3: `name` and `clock` are exhaustive matches, so a timing without either does not compile;
  capi/src/timings.rs#every_timing_has_a_name_of_its_own_and_a_clock fails a name that is empty, not lowercase-and-dash,
  or shared, a clock the core does not name, or a label too long for a MorkText; capi/tests/c_api.rs#every_timing_code_is_named_with_its_clock_and_no_other_code_is
  holds the call to the same. Both pass locally (targeted `cargo test -p mork-capi`).
- Criterion 4: CI 48232311107 green on 085fa609 after the Fable review's fixes (linux 7m10s, windows 2m40s). Before them: CI 48230925448 green on 9d9c8db3 (linux 7m7s, windows 2m40s); 48230354367 failed on clippy similar_names in the new C API test, fixed; 48230287334 was cancelled when superseded, before the owner's rule not to cancel in-flight runs reached me.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: D-NBONQOCRU2UWE2FN's last sentence names `mork_core_timing_info` (capi/src/ffi.rs) and `MorkTiming::clock` (capi/src/timings.rs) in place of B-P4VGVR7UAOKN7D52, and both join its refs, as the item's notes ask.
- [x] decision: D-GFA2WEPZTFD5MWA7's consequence "the timing names and clocks … move to the core (backlog)" is done for the timings: say so, with refs capi/src/timings.rs#MorkTiming, capi/src/ffi.rs#mork_core_timing_info and core/src/clock.rs#WALL; the player folder and the XDG rule stay backlog.
- [x] decision: D-GFA2WEPZTFD5MWA7's Decision gains the sentence: "A clock's label sits beside the core's reader of it (`clock::WALL`, `thread_cpu::CLOCK`); a clock only the client reads is labelled beside the timing table in capi (`GPU_TIMER`), as the core knows no graphics (D-WAITJHUJJGGWCIPM)."
- [x] backlog: B-3NCM2M2I7ER7NRNT's third note (line 14) points at B-P4VGVR7UAOKN7D52, which this unit consumed; it becomes: "The clock's label is `MorkTiming::clock` (capi/src/timings.rs): a clock move changes that match and the variant's doc comment."

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 phase execute → finalize
