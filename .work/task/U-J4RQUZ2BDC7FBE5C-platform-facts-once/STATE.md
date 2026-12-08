---
phase: finalize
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
Finalize-ready. The lead records the Harvest's texts below on main and closes the unit.

## Evidence
- Criterion 1: DESIGN.md holds the history (commits 2eb3401, 9470756, e3bf7af, 0fbd47c; review 5 finding 2), a
  23-row inventory, the root cause, options A-D and one recommendation. No CI run bears on it: nothing has drifted
  yet.
- Probe: cbindgen 0.29.4 on a scratch crate skips `&str`, `&CStr` and byte-string constants, and maps a
  `#[cfg(windows)]` integer to `#if defined(_WIN32)` with `[defines]`.
- Criterion 2: Fable's review (2026-12-09): no blockers, 6 should-fix findings and 4 nits, all applied. They are
  answered in DESIGN.md's Review section.
- Criterion 3:
  - Call 1: the owner answered drive-calls/2026-12-09-platform-facts on 2026-12-09 with rule = core-owns (option
    A).
  - Call 2, the worker jobs' clock: settled by the lead, as following from D-NBONQOCRU2UWE2FN. B-3NCM2M2I7ER7NRNT
    is widened (main, b866189): worker-job, mesh-job and column-job are timed on the worker thread's CPU.
  - The follow-up work is the decision and the three backlog items below.

## Harvest
Exact texts for the lead. B-SPP6YLLTA6QMKTXC was merged into B-3NCM2M2I7ER7NRNT by the curation. Step 1 takes over
that item's label note, so the lead drops the note from B-3NCM when step 1 is recorded.

- [x] decision:

  ```
  ---
  status: accepted
  date: 2026-12-09
  read_if:
    - you add a fact the C client finds by asking the system (a path, a clock or its label, an environment value)
    - you add a reading of the system to the core or the server that the C client also makes
    - you add a C API call that answers a fact rather than a rule
  refs:
    - capi/src/ffi.rs
    - core/src/thread_cpu.rs
    - client/src/platform.c
    - client/src/threads.c
  ---

  # <id> Facts of the C API's contract are the core's; a binary reads the system itself only for itself

  ## Context
  The core, the server and the C client each read the system through their own platform layer. Some facts were
  written in both: the thread CPU clock's label, each timing's name and clock, and the rule that finds the player's
  folder, whose contents the core owns. Nothing tied the copies together. A replacement client on the C API
  (D-3HPAQES75JLJC2T7) would have had to find them again by itself. The stack retrospective's inventory is in
  platform-facts-once (owner, 2026-12-09).

  ## Decision
  - A fact is the contract's when every client must state it the same way, to be correct or for its reports to
    compare. The core owns it, and a client asks for it through the C API. A text crosses as a `MorkText` the
    client lends, and a count crosses as a header constant asserted against the core.
  - A fact that serves only one binary stays in that binary's platform layer.
  - D-EXHBTKQYWWCHTYMC's "the C client owns platform" is read through D-WAITJHUJJGGWCIPM's first bullet: a rule
    found by asking the system is still a rule, and lives in the core.
  - A contract fact that each binary must read for itself is a forced copy. Its meaning is pinned once, in a
    decision and in the API's docs, and each side reads it. Today there is one: the thread CPU reading. The server
    has no C, and the C client reads its own threads by their handles, which the core cannot see
    (D-NBONQOCRU2UWE2FN).

  ## Why
  A fact written twice drifts, and a test per copied fact is a cost forever. That test would not exist for a
  client someone else writes. The core is the one place every client links, so a fact stated there is stated once
  for all of them. cbindgen carries no text constants, so the API's calls, not the header, carry the texts. A
  forced copy cannot be removed, only kept honest: its two readings are never compared as values, so the meaning
  is what must agree.

  ## Consequences
  - Each binary's own needs stay its own: the monotonic clock, sleeps, priorities, exit statuses, the wide calls
    and argument handling, and the C client's memory and launch reports. Only durations cross the API, never
    timestamps, so the two monotonic clocks need not agree.
  - The timing names and clocks, the player folder and the XDG rule move to the core (backlog). Each C API call
    they add bumps the API version, as api-version-bumps settles.
  - Revisit if the C API ever has to stand without a core, which no client does today.
  ```

- [x] backlog (step 1):

  ```
  ---
  created: 2026-12-09
  priority: '2'
  ---

  # <id> The core names each timing and the clock it is read on; the client's report asks

  ## Why
  client/src/report.c#timing_name and #timing_clock hold the 19 timings' names and clocks by hand, and
  client/src/platform.c#THREAD_CPU_CLOCK copies core/src/thread_cpu.rs#CLOCK; the server writes "wall" as literals.
  A clock change in the core (B-3NCM2M2I7ER7NRNT) would leave the client's report naming the old clock, with
  nothing failing. Whoever reads a client report beside a server report, or writes a client on the C API, needs
  the core's word for both.

  ## Notes
  - D-<platform-facts decision>, step 1 of platform-facts-once's DESIGN.md.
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
      clock through their own platform layer, a forced copy (D-<platform-facts decision>); each report takes the
      clock's label from the core, the server from thread_cpu, the client through mork_core_timing_info";
    - capi/src/ffi.rs#mork_core_timing_info joins its refs.
  ```

- [x] backlog (step 2):

  ```
  ---
  created: 2026-12-09
  priority: '3'
  ---

  # <id> The core finds the player's folder; the client asks for it

  ## Why
  client/src/platform.c#player_folder holds the rule for where a player's key and trusted servers live
  (XDG_DATA_HOME, HOME, APPDATA), while the core owns what the folder holds (core/src/net/trust.rs) and the pins'
  path (mork_core_known_servers). A client written on the C API that found another folder would make a new key
  there: a new character to every server, and every trusted server asked about again. The player who switches
  clients has the problem.

  ## Notes
  - D-<platform-facts decision>, step 2 of platform-facts-once's DESIGN.md.
  - mork_core_player_folder(out, capacity), a call that needs no core:
    - a new MorkResult, NoPlayerFolder, when the system names none; launch.c turns it into the message it prints
      today;
    - BadArgument for a null or short out, as mork_core_known_servers answers.
  - std::env::var_os reads Windows' environment wide, so the UTF-8 conversion is std's.
  - platform.c loses player_folder, folder_in and utf8_environment, and the client then reads no environment
    value.
  - --player and MorkConfig::player_dir stay: the client still names the folder at init, and only the default
    comes from the core.
  - scripts/client-test.sh's APPDATA scenario keeps proving it on wine.
  - It changes the C API, so it waits for task/api-version-bumps (the digest, owner-approved 2026-12-09) to land.
  - D-CSBQZ7QMHLKMANLS, when this lands:
    - client/src/platform.c#player_folder leaves its refs;
    - its Decision's "and every path and environment value is converted at the call that needs it" becomes "and
      every path is converted at the call that needs it; the client reads no environment value, as the player's
      folder is the core's (mork_core_player_folder)".
  ```

- [x] backlog (step 3):

  ```
  ---
  created: 2026-12-09
  priority: '3'
  ---

  # <id> One XDG folder rule in the core, for the player's folder and the asset cache

  ## Why
  The XDG rule that a relative path in the variable is ignored is written twice, and the copies disagree:
  client/src/platform.c#folder_in ignores a relative XDG_DATA_HOME, and tools/assets/src/cache.rs#default_root
  accepts a relative XDG_CACHE_HOME. Whoever sets an odd environment gets two behaviours from one project.

  ## Notes
  - D-<platform-facts decision>, step 3 of platform-facts-once's DESIGN.md. It follows step 2, which moves the
    player folder's rule into the core.
  - One helper in mork-core, which tools/assets already depends on, serves both.
  - It changes the C API only if step 2 has not landed. If it lands after step 2, it needs no version bump. Either
    way it is ordered after task/api-version-bumps (the digest, owner-approved 2026-12-09).
  ```

- [x] learning:

  ```
  ---
  date: 2026-12-09
  read_if:
    - you want a text constant from Rust in the generated C header
    - you put a per-target constant in the header
  refs:
    - capi/cbindgen.toml
    - scripts/header.sh
  ---

  # <id> cbindgen 0.29.4 carries no text constant into the header; an integer under a cfg needs a [defines] entry

  ## Observation
  On a scratch crate, cbindgen 0.29.4 skipped `&str`, `&CStr` and byte-string constants with "Unsupported literal
  expression" and wrote nothing for them; integer and char constants came through. A `#[cfg(windows)]` integer
  came out under `#if defined(_WIN32)` once `[defines] "windows" = "_WIN32"` was set.

  ## Why it matters
  A text the client must agree with the core on cannot cross as a header constant: it crosses through a call
  that writes it into a `MorkText` the client lends. A per-target number can cross in the one header that is
  generated for both targets, given the mapping.
  ```

- perf: no performance surface. This is a design; the proposed calls run once per report or once at start.
- [x] backlog: the owner's call on the worker jobs' clock. The lead settled it by widening B-3NCM2M2I7ER7NRNT
  (b866189).

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 design: inventory, root cause, options, recommendation; Fable review answered
- 2026-12-09 owner: rule = core-owns (option A), drive-calls/2026-12-09-platform-facts; the lead settled call 2 by
  widening B-3NCM (b866189); the Harvest's texts are written out for the lead; finalize-ready
- 2026-12-09 phase execute → finalize
