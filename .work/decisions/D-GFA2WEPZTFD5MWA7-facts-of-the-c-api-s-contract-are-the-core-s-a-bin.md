---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you add a fact the C client finds by asking the system (a path, a clock or its label, an environment value)
  - you add a reading of the system to the core or the server that the C client also makes
  - you add a C API call that answers a fact rather than a rule
refs:
  - capi/src/ffi.rs
  - core/src/thread_cpu.rs
  - capi/src/timings.rs#MorkTiming
  - capi/src/ffi.rs#mork_core_timing_line
  - capi/src/walk_report.rs
  - core/src/clock.rs#WALL
  - client/src/platform.c
  - core/src/folders.rs#absolute
  - client/src/threads.c
---

# D-GFA2WEPZTFD5MWA7 Facts of the C API's contract are the core's; a binary reads the system itself only for itself

## Context
The core, the server and the C client each read the system through their own platform layer. Some facts were
written in both: the thread CPU clock's label, each timing's name and clock, and the rule that finds the player's
folder, whose contents the core owns. Nothing tied the copies together. A replacement client on the C API
(D-3HPAQES75JLJC2T7) would have had to find them again by itself. The stack retrospective's inventory is in
platform-facts-once (owner, 2026-12-09).

## Decision
- A fact is the contract's when every client must state it the same way, to be correct or for its reports to
  compare. The core owns it, and a client asks for it through the C API. A bounded label (a timing's name, a clock)
  crosses in a `MorkText` the client lends; a path or a multi-line or oversized report (`mork_core_known_servers`,
  `mork_core_walk_report`, `mork_core_builds_report`) is written whole into an `(out, capacity)` buffer the caller
  lends, and too small a buffer is an error; a count crosses as a header constant asserted against the core.
- A fact that serves only one binary stays in that binary's platform layer.
- D-EXHBTKQYWWCHTYMC's "the C client owns platform" is read through D-WAITJHUJJGGWCIPM's first bullet: a rule
  found by asking the system is still a rule, and lives in the core.
- A contract fact that each binary must read for itself is a forced copy. Its meaning is pinned once, in a
  decision and in the API's docs, and each side reads it. Today there is one: the thread CPU reading. The server
  has no C, and the C client reads its own threads by their handles, which the core cannot see
  (D-NBONQOCRU2UWE2FN).

A clock's label sits beside the core's reader of it (`clock::WALL`, `thread_cpu::CLOCK`); a clock only the client reads is labelled beside the timing table in capi (`GPU_TIMER`), as the core knows no graphics (D-WAITJHUJJGGWCIPM).

## Why
A fact written twice drifts, and a test per copied fact is a cost forever. That test would not exist for a
client someone else writes. The core is the one place every client links, so a fact stated there is stated once
for all of them. cbindgen carries no text constants, so the API's calls, not the header, carry the texts. A
forced copy cannot be removed, only kept honest: its two readings are never compared as values, so the meaning
is what must agree.

## Consequences
- Each binary's own needs stay its own: the monotonic clock, sleeps, priorities, exit statuses, the wide calls
  and argument handling, and the C client's memory and launch reports. A reading of the client's clock may
  cross the API, but the core only ever takes differences of the client's own readings, so the two monotonic clocks
  need not agree.
- The timing names and clocks are the core's (task/timing-names: `MorkTiming`, `clock::WALL`), and so are the whole lines reports print (`mork_core_timing_line`, which a profile holds too, and the `(out, capacity)` walk and predicted-build report calls `mork_core_walk_report` and `mork_core_builds_report` backed by `capi/src/walk_report.rs`, so every client and harness reader agrees on the report contract); the player folder and the XDG rule are the core's too (task/player-folder: `mork_core_player_folder`, core/src/folders.rs), and the XDG rule (an empty or relative value is unset) is held to every variable a folder is found by, HOME and APPDATA included. Each C API call they add changes the API digest (task/api-version-bumps).
- Revisit if the C API ever has to stand without a core, which no client does today.
