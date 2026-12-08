# Design

## Problem

The Rust side (core, capi, server, tools) and the C client each read the system through their own platform layer,
and some facts end up written in both. Review 5 (finding 2,
`.work/milestone/U-BGHIMD6A7ESFRYR4-shared-world/review-overarching-2026-12-08f.md`) found the thread CPU clock's
label held by hand in `core/src/thread_cpu.rs#CLOCK` and `client/src/platform.c#THREAD_CPU_CLOCK`, with no test
between them (B-SPP6YLLTA6QMKTXC). The question is which facts both layers state, which of those copies the
architecture forces, and how each of the rest gets one owner.

### Evidence from history

- `2eb3401` (2026-12-04) gave each client timing a printed clock: `client/src/report.c#timing_name` and
  `#timing_clock` were written in C beside the `MorkTiming` enum, whose codes the header carries but whose names and
  clocks it cannot (strings do not cross through cbindgen, below).
- `9470756` (2026-12-08, task tick-cpu) gave the server thread CPU. It copied the C client's reader and its label
  into `core/src/thread_cpu.rs`, and the module comment says so ("It reads the clock the C client's `thread_cpu_ns`
  reads"). D-NBONQOCRU2UWE2FN's consequences then recorded the split and left the label to B-SPP6.
- `e3bf7af` and `0fbd47c` (2026-12-07) made the C client read APPDATA and its arguments wide (D-CSBQZ7QMHLKMANLS).
  The player folder's rule lives only in C (`client/src/platform.c#player_folder`), while the core owns what is in
  the folder (`core/src/net/trust.rs#PLAYER_KEY`, `#KNOWN_SERVERS`, `#FOLDER_LOCK`) and already answers the pins'
  path through the API (`mork_core_known_servers`).
- B-3NCM2M2I7ER7NRNT is queued to move `Pump` and `ActorsPump` from wall to thread CPU. Today that change is made
  in `capi/src/timings.rs`, and `report.c#timing_clock` would go on printing `[wall]` unless someone remembers it.
  Nothing would fail.
- No CI run has failed on any of these. The drift has not happened yet. It is caught only by a reviewer reading
  both files.

### Probe: what the generated header can carry

cbindgen 0.29.4, the pinned version, was run on a scratch crate. It skips `&str`, `&CStr` and byte-string
constants ("Unsupported literal expression"). It emits integer and char constants, and with
`[defines] "windows" = "_WIN32"` it puts a `#[cfg(windows)]` integer under `#if defined(_WIN32)`. So the header can
carry a number per target but no text.

## Inventory

"Pinned" means a test or the compiler fails when the copies part.

| # | Fact | Rust | C | Agree today | Pinned |
|---|------|------|---|-------------|--------|
| 1 | Reading the calling thread's CPU | `core/src/thread_cpu.rs#used` (`CLOCK_THREAD_CPUTIME_ID`; `GetThreadTimes` kernel+user) | `client/src/platform.c#thread_cpu_ns`, same calls | yes | no; each side tests only its own behaviour (`thread_cpu.rs` test) |
| 2 | Another thread's CPU, by handle | none | `client/src/threads.c#thread_cpu_of`, `platform.c#windows_thread_cpu_ns` | C only | n/a |
| 3 | Thread CPU clock label, per target | `thread_cpu::CLOCK` (printed by `server/src/stats.rs`) | `platform.c#THREAD_CPU_CLOCK` (printed by `report.c`) | yes | **no** (B-SPP6) |
| 4 | Clock of each of the 19 timings | `capi/src/timings.rs#MorkTiming` doc comments; the core's own `Pump`/`ActorsPump` timed by `Instant`, workers' by `core/src/clock.rs` | `report.c#timing_clock` | yes where Rust says; Rust's docs are silent for `WorkerJob`, `WorkerLatency`, `MeshJob` and `ColumnJob`, which C prints as wall | **no**; B-3NCM would break it silently |
| 5 | Name of each of the 19 timings | `MorkTiming` variants | `report.c#timing_name` (kebab-case, by hand); `scripts/frames.sh` (15 names) and `scripts/ui-screen.sh` (3) list them again | yes | partly: `-Wall -Werror` (`-Wswitch`) catches a missing case, and a wrong name fails the frame and UI-screen runs whose lists hold it |
| 6 | Timing codes | `MorkTiming` `#[repr(u32)]` | the generated header | yes | generated (the model) |
| 7 | Monotonic clock | `core/src/clock.rs` (`Instant`: `CLOCK_MONOTONIC` / QPC) | `platform.c#now_ns` (`CLOCK_MONOTONIC` / QPC), `threads.c#signal_wait_ms` | yes | no; only durations cross the API (`mork_core_record_timing`), never timestamps, so the two never need to agree |
| 8 | Time units (ns per s, FILETIME's 100 ns) | `Duration`; `thread_cpu.rs` `UNIT_NANOS` | `platform.h` `NANOS_PER_*`; `platform.c` `FILETIME_HZ` | yes | no. These are unit conversions, which PILLARS allows as named literals |
| 9 | Where the player's folder is (`$XDG_DATA_HOME/mork`, `$HOME/.local/share/mork`, `%APPDATA%\mork`) | none; the core owns its contents (`trust.rs`) and the pins' path (`mork_core_known_servers`) | `platform.c#player_folder`, `#folder_in`, `#utf8_environment` | C only, so the ownership is split | the C side only: `scripts/client-test.sh` (wine, APPDATA outside ASCII) |
| 10 | XDG rule: a relative path in the variable is ignored | `tools/assets/src/cache.rs#default_root` accepts a relative `XDG_CACHE_HOME` | `platform.c#folder_in` ignores it | **no** | no |
| 11 | Mode of the crash log, which both write | `core/src/panic_hook.rs#append`: `OpenOptions` default, 0666 less umask | `client/src/crash_log.c#on_signal`: 0644 less umask | under any umask that clears group and other write (022, 027, 077); not under 002 | no |
| 12 | Paths cross the API as UTF-8 | `capi/src/ffi.rs` (a path that is not UTF-8 is `None`, so `BadArgument`) | D-CSBQ, `platform.c` | yes on Windows; on Linux a `HOME` or argument that is not UTF-8 passes through C and the core refuses it | `capi/tests/c_api.rs#an_unusable_player_folder_is_an_error_at_init` (null only) |
| 13 | Windows wide calls | std does them inside | `platform.c` (arguments, environment, `fopen`, attributes); `crash_log.c` (`CreateFileW`) | no shared fact | n/a |
| 14 | Thread and core counts | content (`client.json` threads, `server.json` `generation_threads`, `core/src/content/mod.rs#MAX_THREADS`); neither side detects cores | the same values through `MorkSettings` | yes | single owner |
| 15 | Page size, resident memory, process age | none (the server reports none) | `platform.c#resident_bytes`, `#process_age_ns` | C only | n/a; it would become a copy the day the server reports memory |
| 16 | Sleep and timed waits | `std::thread::sleep`, tokio | `platform.c#sleep_ms`, `threads.c#signal_wait_ms` | no shared fact | n/a |
| 17 | Stderr prefixes | the program's name (`mork-server:`, `mork-content:`, `mork-assets:`) | a subsystem (`terrain:`, `ui:`, `actors:`) or none (`launch.c`) | no shared fact; two conventions | n/a |
| 18 | Crash record heads | `mork-core PANIC` (`panic_hook.rs`) | `mork-client FATAL` (`crash_log.c`) | different on purpose | each by its own test (`core/tests/crash_log.rs`, `scripts/client-test.sh`) |
| 19 | Block sizes and alignment, numeric header constants | footprint calls; `capi/src/state.rs` literals behind `const` asserts | the header | yes | generated and asserted (the model) |
| 20 | Default crash log path | none (taken from the config) | `window_main.c` `DEFAULT_CRASH_LOG` | C only | n/a |
| 21 | The wall clock's label | literals in `server/src/stats.rs` (`tick lateness [wall]`, `tick busy [wall]`, `generation work [wall]`) and `server/tests/support/mod.rs` | `report.c#timing_clock` `"wall"` | yes | no |
| 22 | Thread priority | none (the core's workers set none, `core/src/workers.rs`) | `threads.c#thread_abandon` (idle priority) | C only | n/a |
| 23 | Exit statuses: 2 for usage, 1 for failure | `server/src/main.rs`, `tools/*/src/main.rs` | `headless_main.c`, `window_main.c#sokol_main` | yes, by convention; each program's own | each program's scripts |

Twenty-three facts. Nine of them are written on both sides (1, 3, 4, 5, 7, 8, 10, 11, 21). Eleven are held on one
side only, by neither, or by each program for itself (2, 9, 13–18, 20, 22, 23), and two are owned once already
(6, 19). Fact 12 is a contract both sides keep. Of the nine, five can drift and nothing would notice: the clock
labels (3, 21), the clock table (4), the name table (5, which the scripts' runs pin only in part) and the XDG rule
(10). Fact 9 has only one copy, but its ownership is split: the client decides where the folder is and the
core decides what is in it.

The worst cases:
- **The timing table (4, 5).** 38 hand-copied labels. B-3NCM is about to change two of the clocks, and the report
  would then print a wrong clock with nothing failing.
- **The player folder (9).** Under D-3HPAQES75JLJC2T7 a replacement client must find the same folder by itself, or
  the player gets a new key there: to a server that is a new character, and every trusted server is asked about
  again. It is a game fact that has ended up in the C client's platform layer.
- **The thread CPU label (3)**, review 5's finding: two copies of the same text on two targets.

## Root cause

D-EXHBTKQYWWCHTYMC's consequence says "the C client owns platform, rendering, audio, UI and input". It has been read
as "a fact found by asking the system is C's". D-WAITJHUJJGGWCIPM's first bullet already says otherwise: every rule
lives in the core, and the C client does only what needs a GPU, an audio device, a window or a person. Some facts
the system answers are rules of the game's contract, not of one binary's adapter. A fact is sorted on two axes.

**Owner: contract or adapter.** A fact belongs to the contract when every client must state it the same way to be
correct, or for its reports to be comparable. It belongs to a binary's platform layer when it only serves that
binary.

**Copy: forced or accidental.** A copy is forced when each binary has to read the system for itself, because the
reading cannot cross the API (the server has no C, and the core cannot see the client's threads). A forced copy of
a contract fact is pinned by its meaning, as D-NBON pins the thread CPU clock, not by a value.

Contract facts with forced copies (the meaning is pinned once; the reading is done twice):
- Reading a thread's CPU (1). The server has no C, and the C client must read its own threads by handle (2), which
  the core cannot see. D-NBON already says this. Calling the core for the client's own thread would leave the
  by-handle reader in C, so it would add a path without removing one.

Adapter facts (each binary for itself, nothing crosses the API): the monotonic clock (7), the units (8), sleeps and
waits (16), the wide calls and argument handling (13), priority (22), exit statuses (23) and the C-only reports (15,
20).

Contract facts with accidental copies (C, or a second Rust file, states what the core should state once):
- The timing names and clocks (4, 5), and with them the clock labels (3, 21). `MorkTiming` is the core's type, and
  its doc comments already state most of the clocks. The C table exists because the header cannot carry text, and
  because no call to ask for it was added when the codes were. The `wall` label is also written as a literal on the
  Rust side, in `stats.rs` and the test support.
- The player folder's place (9). The core owns the folder's contents and the pins' path but not where the folder
  is: a rule outside the core, against D-WAIT's first bullet.
- The XDG rule (10). It is one rule, written twice, in the tools and in C, and the two copies already differ.
- The crash log's mode (11). Minor, and the two writers keep different records on purpose.

## Approach

**The core owns every contract fact, and the C client asks through the C API (option A below).** Adapter facts and
forced copies stay in each binary's platform layer. A decision names them, so the next reviewer does not flag them
again.

What moves, in order:

1. **The timing vocabulary, first.** It closes B-SPP6, and it has to land before or with B-3NCM, which changes two
   clocks.
   - A call that needs no core, as `mork_core_load_settings` needs none, writes a timing code's name and clock into
     the client's struct: for example `mork_core_timing_info(code, *MorkTimingInfo)`. The texts are carried as
     `MorkText` fields (`capi/src/settings.rs#MorkText`), so the core lends the client nothing (PILLARS, the C API).
   - A code that names none answers `BadArgument`, as `timing_summary` does (`capi/src/state.rs#timing_summary`).
   - How many codes there are is a number, so it crosses as a header constant held to `MorkTiming::ALL` by a
     `const` assert, as `MORK_DECLINE_TEXTS` is (`capi/src/settings.rs`). `report.c` loops to it instead of to its
     own `nullptr` sentinel.
   - The clock texts are core constants: `thread_cpu::CLOCK` per target, a `wall` beside it, and `gpu timer`.
     `server/src/stats.rs` and `server/tests/support/mod.rs` print the `wall` constant in place of their literals.
   - `report.c` keeps the line's format and loses `timing_name`, `timing_clock` and `THREAD_CPU_CLOCK`.
   - The names then live in one Rust table. `scripts/frames.sh` and `scripts/ui-screen.sh` keep their own lists of
     the names they read, pinned by their runs.
   - The call reports the clock each timing is read on today; it changes no clock. The four worker timings are
     wall in the code (`core/src/workers.rs` times them by `clock::now_ns`). `WorkerLatency` is a latency, which
     D-NBON names as wall. `WorkerJob`, `MeshJob` and `ColumnJob` are job durations, which D-NBON's "the frame
     interval and the latencies alone are wall-clock" does not allow. That is the owner's call (below), not a doc
     comment's.
2. **The player folder, second.** A call that needs no core, `mork_core_player_folder(out, capacity)`, holds the
   XDG/APPDATA rule in Rust.
   - Rust's `std::env::var_os` reads Windows' environment through the wide calls, so the UTF-8 conversion is std's.
   - When the system names no folder, it answers a new result, `NoPlayerFolder`, which `launch.c` turns into the
     message it prints today. A short `out` stays `BadArgument`, as in `mork_core_known_servers`.
   - `platform.c` loses `player_folder`, `folder_in` and `utf8_environment`, and with them the client's only
     environment read.
   - The `--player` flag and `MorkConfig::player_dir` stay as they are: the client still names the folder at init,
     and only the default comes from the core. A replacement client gets the same folder by asking the same call.
   - `scripts/client-test.sh`'s APPDATA scenario keeps proving it on wine.
3. **Then, small:** one XDG helper in the core that `tools/assets` uses too (it already depends on `mork-core`),
   so the relative-path rule (10) is written once. The crash log's mode (11) is left alone, with the reason in the
   decision: the two writers append different records to a file the player sends, both as the user, and they
   agree under every usual umask.

Each call bumps `MORK_API_VERSION` once, so steps 1 and 2 bump it twice unless they land together. This touches
U-5S3TCUXKA77RGVJD (api-version-bumps): if those units run in parallel, they must not take the same number.

Not moved: the thread CPU reader (1), which is forced. Its agreement is a matter of meaning, and that meaning is
pinned by D-NBON and by the `MorkTiming` docs. No cross-test is added, because the two readings are never compared
as values.

Records the lead rewrites as the steps land:
- D-NBONQOCRU2UWE2FN's last sentence, which should name the call in place of B-SPP6.
- D-CSBQZ7QMHLKMANLS's refs (`platform.c#player_folder` goes) and its "every … environment value is converted"
  (the client then reads none).

## Alternatives considered

- **A. The core owns the facts, and C asks through the C API.**
  - Cost: two calls, one struct and one result, about 80 lines of Rust with their tests, and an API version bump
    per call.
  - What it removes: about 110 lines of C (the two tables, the label, and the folder and environment code), facts
    3, 4, 9 and 21, fact 5's C copy, and fact 10 with the helper.
  - Risk: the C API grows by two calls that are not about play. But both move logic out of C, which is the question
    D-WAITJHUJJGGWCIPM asks of every new function. Both have precedents: `mork_core_known_servers` returns a path,
    and `MorkSettings` carries texts.
  - It fits D-3HPA best, because a replacement client inherits the vocabulary and the folder, and the lean client
    gets smaller. **Chosen.**
- **B. A generated shared header of constants.** It is cheap for numbers, and it is already the model (literals
  behind `const` asserts in `capi/src/state.rs` and `settings.rs`).
  - cbindgen 0.29.4 drops string constants (probe above). So a label could cross only as a number, with a C table
    turning it into text again, which is the same copy moved somewhere else.
  - It cannot state a fact that depends on the environment (9) or a table of names (4, 5).
  - On its own it removes nothing. It stays the right tool for numeric facts, such as the count of timings in A.
- **C. Keep both, with a cross-check test per fact.** It changes no design.
  - Each check needs both sides visible to one test: D-WAIT's one C test printing `THREAD_CPU_CLOCK`, the client's
    report compared with a Rust list, and the folder under a controlled environment compared with a Rust function
    that does not exist.
  - That is a test per fact, forever, and another for each new fact. It removes nothing, and a replacement client
    still has to find the folder by itself.
  - It would fit only forced copies, and for those (1, 7) there is no deterministic value to compare.
- **D. A C platform shim the Rust side links.** **Rejected.**
  - The core would depend on the client's code, the wrong way round.
  - std already does the wide/UTF-8 work the shim would bring.
  - It removes only the Rust thread CPU reader, which is a forced copy.
- **A variant: the core formats whole report lines.** Rejected. Presentation is the client's, the scripts parse the
  client's format, and the server prints a different one (`ServerStats`). Only the facts move.

## Risks & open questions

- Labels as text across the API: D-WAIT asks for neutral data. A clock's name is a fact the report must print, not
  a presentation choice, and `MorkSettings` already carries texts. An enum `MorkClock` with a separate call to name
  it would add a type and leave the text where it is. One text field is simpler.
- On Linux, a `HOME` that is not UTF-8 would fail in the core's folder call instead of later at init. The core's
  path rule is UTF-8 (`ffi.rs`), so the failure only arrives sooner and says why. It is not a new limit.
- The calls, as answered on 2026-12-09:
  1. Option A as the rule, recorded as a decision that reads D-EXHB's "C owns platform" through D-WAIT's first
     bullet. **The owner chose core-owns (option A)** (drive-calls/2026-12-09-platform-facts).
  2. The worker job timings (`WorkerJob`, `MeshJob`, `ColumnJob`). **The lead settled this as following from
     D-NBON:** B-3NCM is widened, so they are timed on the worker thread's CPU.

## Review

Fable reviewed this document on 2026-12-09. It found no blockers, and it confirmed the inventory's rows, the
commits, the precedents and option A's fit with D-WAIT and D-3HPA. Its findings and their answers:

1. The `wall` label is also written in `server/src/stats.rs` and the server's test support. **Applied:** row 21,
   and step 1 prints one core constant.
2. Row 5 and "A removes fact 5" were overstated, because the scripts list the names again. **Applied:** row 5 says
   the runs pin the names in part, and A removes only the C copy.
3. Labelling the worker jobs "wall" in a doc would settle a point against D-NBON. **Applied:** step 1 reports
   today's clocks, and the question is the owner's (call 2).
4. The carrier for the text was unnamed, and PILLARS forbids lending the client a pointer into the core.
   **Applied:** `MorkText` fields written into the client's struct.
5. There was no result for "the system names no folder". **Applied:** `NoPlayerFolder`, with `BadArgument` kept
   for a short buffer.
6. D-CSBQ's refs and text break at step 2. **Applied:** listed with D-NBON for the lead.
7. Option D's "pure Rust server" and D-25NN arguments were false (`ring` builds C, and `cc` is in `Cargo.lock`).
   **Applied:** dropped. The rejection stands on the dependency direction and on std's wide calls.
8. "One bump" contradicted the separate steps. **Applied:** one bump per call.
9. Row 11's umask was too narrow. **Applied.**
10. The nearest count precedent is `MORK_DECLINE_TEXTS`; priority and exit statuses were missing; the root-cause
    test needed a second axis. **Applied:** the precedent is cited, rows 22 and 23 are added, the root cause has
    two axes, and it rests on D-WAIT's first bullet.
