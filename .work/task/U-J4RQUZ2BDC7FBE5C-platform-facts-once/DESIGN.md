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
| 5 | Name of each of the 19 timings | `MorkTiming` variants | `report.c#timing_name` (kebab-case, by hand); `scripts/frames.sh` and `scripts/ui-screen.sh` read the names | yes | completeness only: `-Wall -Werror` (`-Wswitch`) catches a missing case, not a wrong name |
| 6 | Timing codes | `MorkTiming` `#[repr(u32)]` | the generated header | yes | generated (the model) |
| 7 | Monotonic clock | `core/src/clock.rs` (`Instant`: `CLOCK_MONOTONIC` / QPC) | `platform.c#now_ns` (`CLOCK_MONOTONIC` / QPC), `threads.c#signal_wait_ms` | yes | no; only durations cross the API (`mork_core_record_timing`), never timestamps, so the two never need to agree |
| 8 | Time units (ns per s, FILETIME's 100 ns) | `Duration`; `thread_cpu.rs` `UNIT_NANOS` | `platform.h` `NANOS_PER_*`; `platform.c` `FILETIME_HZ` | yes | no. These are unit conversions, which PILLARS allows as named literals |
| 9 | Where the player's folder is (`$XDG_DATA_HOME/mork`, `$HOME/.local/share/mork`, `%APPDATA%\mork`) | none; the core owns its contents (`trust.rs`) and the pins' path (`mork_core_known_servers`) | `platform.c#player_folder`, `#folder_in`, `#utf8_environment` | C only, so the ownership is split | the C side only: `scripts/client-test.sh` (wine, APPDATA outside ASCII) |
| 10 | XDG rule: a relative path in the variable is ignored | `tools/assets/src/cache.rs#default_root` accepts a relative `XDG_CACHE_HOME` | `platform.c#folder_in` ignores it | **no** | no |
| 11 | Mode of the crash log, which both write | `core/src/panic_hook.rs#append`: `OpenOptions` default, 0666 less umask | `client/src/crash_log.c#on_signal`: 0644 | under umask 022 only | no |
| 12 | Paths cross the API as UTF-8 | `capi/src/ffi.rs` (a path that is not UTF-8 is `None`, so `BadArgument`) | D-CSBQ, `platform.c` | yes on Windows; on Linux a `HOME` or argument that is not UTF-8 passes through C and the core refuses it | `capi/tests/c_api.rs#an_unusable_player_folder_is_an_error_at_init` (null only) |
| 13 | Windows wide calls | std does them inside | `platform.c` (arguments, environment, `fopen`, attributes); `crash_log.c` (`CreateFileW`) | no shared fact | n/a |
| 14 | Thread and core counts | content (`client.json` threads, `server.json` `generation_threads`, `core/src/content/mod.rs#MAX_THREADS`); neither side detects cores | the same values through `MorkSettings` | yes | single owner |
| 15 | Page size, resident memory, process age | none (the server reports none) | `platform.c#resident_bytes`, `#process_age_ns` | C only | n/a; it would become a copy the day the server reports memory |
| 16 | Sleep and timed waits | `std::thread::sleep`, tokio | `platform.c#sleep_ms`, `threads.c#signal_wait_ms` | no shared fact | n/a |
| 17 | Stderr prefixes | the program's name (`mork-server:`, `mork-content:`, `mork-assets:`) | a subsystem (`terrain:`, `ui:`, `actors:`) or none (`launch.c`) | no shared fact; two conventions | n/a |
| 18 | Crash record heads | `mork-core PANIC` (`panic_hook.rs`) | `mork-client FATAL` (`crash_log.c`) | different on purpose | each by its own test (`core/tests/crash_log.rs`, `scripts/client-test.sh`) |
| 19 | Block sizes and alignment, numeric header constants | footprint calls; `capi/src/state.rs` literals behind `const` asserts | the header | yes | generated and asserted (the model) |
| 20 | Default crash log path | none (taken from the config) | `window_main.c` `DEFAULT_CRASH_LOG` | C only | n/a |

Twenty facts. Eight of them are written on both sides (1, 3, 4, 5, 7, 8, 10, 11). Nine are held on one side only, or
by neither (2, 9, 13–18, 20), and two are owned once already (6, 19). Fact 12 is a contract both sides keep. Of the
eight, four can drift and nothing would notice: the clock label (3), the clock table (4), the name table (5) and the
XDG rule (10). Fact 9 has only one copy, but its ownership is split: the client decides where the folder is and the
core decides what is in it.

The worst cases:
- **The timing table (4, 5).** 38 hand-copied labels. B-3NCM is about to change two of the clocks, and the report
  would then print a wrong clock with nothing failing.
- **The player folder (9).** Under D-3HPAQES75JLJC2T7 a replacement client must find the same folder by itself, or
  the player gets a new key there: to a server that is a new character, and every trusted server is asked about
  again. It is a game fact that has ended up in the C client's platform layer.
- **The thread CPU label (3)**, review 5's finding: two copies of the same text on two targets.

## Root cause

D-EXHBTKQYWWCHTYMC says "the C client owns platform, rendering, audio, UI and input". That sentence has been read
as "a fact found by asking the system is C's". But some facts the system answers are part of the game's contract,
not of one binary's adapter. The test is:

**A fact belongs to the contract when every client must state it the same way to be correct or comparable. It
belongs to a binary's platform layer when it only serves that binary.**

Forced (each binary reads the system for itself, and nothing about it crosses the API):
- Reading a thread's CPU (1). The server has no C, and the C client must read its own threads by handle (2), which
  the core cannot see. D-NBON already says this. Calling the core for the client's own thread would leave the
  by-handle reader in C, so it would add a path without removing one.
- The monotonic clock (7), the units (8), sleeps and waits (16), the wide calls and argument handling (13), and the
  C-only reports (15, 20). Each binary does these for itself.

Accidental (the fact is the contract's, but C says it):
- The timing names and clocks (4, 5), and with them the thread CPU label (3). `MorkTiming` is the core's type, and
  its doc comments already state each clock. The C table exists because the header cannot carry text, and because
  no call to ask for it was added when the codes were.
- The player folder's place (9). The core owns the folder's contents and the pins' path but not where the folder
  is.
- The XDG rule (10). It is one rule, written twice on the Rust side's tools and C, and it already differs.
- The crash log's mode (11). Minor, and the two writers keep different records on purpose.

## Approach

**The core owns every fact of the contract, and the C client asks through the C API (option A below).** Facts that
are forced stay in each binary's platform layer, and a decision names them as forced, so the next reviewer does not
flag them again.

What moves, in order:

1. **The timing vocabulary, first.** It closes B-SPP6, and it has to land before or with B-3NCM, which changes two
   clocks. A call before init, like `mork_core_load_settings` (it needs no core), gives a timing code's name and its
   clock as text: for example `mork_core_timing_info(code, *MorkTimingInfo)`, answering `BadArgument` for a
   code that names none, as `timing_summary` does (`capi/src/state.rs#timing_summary`). How many codes there are
   is a number, so it crosses as a header constant held to `MorkTiming::ALL` by a `const` assert (the
   `state.rs` model), and `report.c` loops to it instead of to its own `nullptr` sentinel. The clock texts are the
   core's: `thread_cpu::CLOCK` per target, `wall` and `gpu timer`. Every `MorkTiming` doc names its clock,
   the four worker timings included. `report.c` keeps the line's format and loses `timing_name`, `timing_clock` and
   `THREAD_CPU_CLOCK`. The server goes on printing `thread_cpu::CLOCK`, so one constant now feeds both reports.
2. **The player folder, second.** A call before init, `mork_core_player_folder(out, capacity)`, holds the
   XDG/APPDATA rule in Rust. Rust's `std::env::var_os` reads Windows' environment through the wide calls, so the
   UTF-8 conversion is std's. `platform.c` loses `player_folder`, `folder_in` and `utf8_environment`. The
   `--player` flag and `MorkConfig::player_dir` stay as they are: the client still names the folder at init, and
   only the default comes from the core. A replacement client gets the same folder by asking the same call.
   `scripts/client-test.sh`'s APPDATA scenario keeps proving it on wine.
3. **Then, small:** one XDG helper in the core that `tools/assets` uses too (it already depends on `mork-core`),
   so the relative-path rule (10) is written once. The crash log's mode (11) is left alone, with the reason in the
   decision: the two writers append different records to a file the player sends, and both open it as the user.

Both calls bump `MORK_API_VERSION` once. This touches U-5S3TCUXKA77RGVJD (api-version-bumps): if the two units run
in parallel, they should not take the same number.

Not moved: the thread CPU reader (1), which is forced. Its agreement is a matter of meaning, and that meaning is
pinned by D-NBON and by the `MorkTiming` doc that says "recorded on the calling thread's CPU". No cross-test is
added, because the two readings are never compared as values.

## Alternatives considered

- **A. The core owns the facts, and C asks through the C API.** It costs two calls and one struct, about 80 lines of
  Rust with their tests, and one API version bump. It deletes about 110 lines of C (the two tables, the label, and
  the folder and environment code). It removes facts 3, 4, 5 and 9, and 10 with the helper. Risks: the C API grows
  by two calls that are not about play. But both move logic out of C, which is the question D-WAITJHUJJGGWCIPM asks
  of every new function, and both have precedents (`mork_core_known_servers` returns a path, and `MorkSettings`
  carries texts). It fits D-3HPA best, because a replacement client inherits the vocabulary and the folder. The
  lean client gets smaller. **Chosen.**
- **B. A generated shared header of constants.** It is cheap for numbers, and it is already the model (`state.rs`
  literals behind `const` asserts). But cbindgen 0.29.4 drops string constants (probe above). So the label could
  cross only as a number, with a C table turning it into text again, which is the same copy moved somewhere else.
  It also cannot state a fact that depends on the environment (9) or a table of names (4, 5). It would remove
  nothing on its own. It stays the right tool for numeric facts.
- **C. Keep both, with a cross-check test per fact.** It changes no design. But each check needs both sides
  visible to one test: the C test of D-WAIT printing `THREAD_CPU_CLOCK`, the client's report compared with a Rust
  list, and the folder under a controlled environment compared with a Rust function that does not exist. That is a
  test per fact, forever, and another for each new fact. It removes nothing, and a replacement client still has to
  find the folder by itself. It fits only forced copies, and for those (1, 7) there is no deterministic value to
  compare.
- **D. A C platform shim the Rust side links.** The core and the server would compile client C: a cc build step in
  a server that is pure Rust today, which works against D-25NNWIRHCCKJBMSL's one-toolchain build. The core would
  depend on the client's code, the wrong way round, and std already does the wide/UTF-8 work that the shim would
  bring. It removes only the Rust thread CPU reader, which is a forced copy. **Rejected.**
- **A variant: the core formats whole report lines.** Rejected. Presentation is the client's, the scripts parse the
  client's format, and the server prints a different one (`ServerStats`). Only the facts move.

## Risks & open questions

- Labels as text across the API: D-WAIT asks for neutral data. A clock's name is a fact the report must print, not
  a presentation choice, and `MorkSettings` already carries texts. An enum `MorkClock` with a separate call to name
  it would add a type and leave the text where it is. One text field is simpler.
- On Linux, a `HOME` that is not UTF-8 would fail in the core's folder call instead of later at init. The core's
  path rule is UTF-8 (`ffi.rs`), so the failure only arrives sooner and says why. It is not a new limit.
- D-NBON's last sentence ("that the two label it alike is B-SPP6YLLTA6QMKTXC's…") is rewritten by the lead once
  step 1 lands, so it names the call.
- The owner's call: whether D-EXHB's "C owns platform" is refined by the contract/adapter test above, which needs a
  decision record.
