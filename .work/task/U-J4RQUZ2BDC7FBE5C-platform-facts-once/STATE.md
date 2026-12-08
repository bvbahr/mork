---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - DESIGN.md holds the friction's evidence from this repo's history (git log, records, CI runs), its root cause, 2-4 options with their cost and what each removes, and one recommendation
  - a Fable review of DESIGN.md's findings and recommendation is answered in it
  - the owner's call is on a dert sheet and recorded; follow-up work is backlog items or units
---

# task/platform-facts-once

## Purpose
Stack retrospective, friction 2: two platform layers (Rust core/server, C client) read the system their own way, so facts are written twice (review 5: the thread-CPU clock label hand-copied in both, untested). Inventory the facts both layers state, and find how each gets one owner.

## Scope
In: an inventory of every platform fact or capability the Rust side (core, capi, server, tools) and the C client
(client/src) both state or implement; which copies the architecture forces; 2-4 options; one recommendation with
the facts that move first (DESIGN.md).
Out: code changes. Each move is its own backlog item or unit once the owner calls it.

## Context & constraints
- D-EXHBTKQYWWCHTYMC (C owns platform), D-WAITJHUJJGGWCIPM (rules in the core, the client asks),
  D-3HPAQES75JLJC2T7 (replacement clients build on the C API), D-CSBQZ7QMHLKMANLS (UTF-8, wide calls),
  D-25NNWIRHCCKJBMSL (one toolchain, a generated header), D-NBONQOCRU2UWE2FN (thread CPU, its split).
- B-SPP6YLLTA6QMKTXC (the label's owner) and B-3NCM2M2I7ER7NRNT (pump timings on thread CPU) are the open items
  this touches; U-5S3TCUXKA77RGVJD (api-version-bumps) runs beside it.
- Reading only: no builds or CI (rob1 loaded). One probe: cbindgen 0.29.4 on a scratch crate.

## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
The owner's two calls (DESIGN.md, Risks: option A as the rule; the worker job timings' clock) go on a dert sheet
(the lead). Then the follow-up work becomes backlog items or units.

## Evidence
- Criterion 1: DESIGN.md holds the history (commits 2eb3401, 9470756, e3bf7af, 0fbd47c; review 5 finding 2), a
  23-row inventory, the root cause, options A-D and one recommendation. No CI run bears on it: nothing has drifted
  yet.
- Probe: cbindgen 0.29.4 on a scratch crate skips `&str`, `&CStr` and byte-string constants, and maps a
  `#[cfg(windows)]` integer to `#if defined(_WIN32)` with `[defines]`.
- Criterion 2: Fable's review (2026-12-09): no blockers, 6 should-fix findings and 4 nits, all applied. They are
  answered in DESIGN.md's Review section.

## Harvest
- [ ] decision: contract facts are the core's and the client asks through the C API; forced copies (the thread CPU
  reader, the monotonic clock, the wide calls) are named and pinned by meaning. This reads D-EXHB's "C owns
  platform" through D-WAIT's first bullet.
- [ ] backlog: the core names each timing and its clock (`mork_core_timing_info`, `MorkText`, a count constant);
  report.c's tables and THREAD_CPU_CLOCK go; the server prints the core's `wall`. Closes B-SPP6; lands before or
  with B-3NCM.
- [ ] backlog: `mork_core_player_folder`, with `NoPlayerFolder`; platform.c's folder and environment code goes;
  D-CSBQ's refs follow.
- [ ] backlog: one XDG helper in the core for the player folder and tools/assets' cache (the relative-path rule).
- [ ] backlog: the owner's call on the worker job timings' clock (amend D-NBON, or widen B-3NCM).
- perf: no performance surface. This is a design; the proposed calls run once per report or once at start.
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 design: inventory, root cause, options, recommendation; Fable review answered
