# Adversarial review: spike/ui Janet host (branch spike/ui-janet, 78eef1c)

Reproducers are in `scripts/` next to this file and the logs are in `out/`. Each was run with
`scripts/run.sh <variant> <frames> <cap s> <script>`, which wraps the spike's own `shot.sh` and adds
a wall-clock kill. The spike's source is unchanged and nothing was committed.

Verdict: three of the five claims fail.
- **"The client keeps drawing" fails.** A script can abort the client through a live `IM_ASSERT`, or hang it for good.
- **"A frame is bounded by the watchdog" fails.** It holds only for bytecode. C code reached from a whitelisted function, and the walker, are not covered.
- **"Memory is bounded by the pool" fails.** ImGui keeps state per title or id in the C heap, outside the pool.

The other two claims hold: the whitelist found no escape, and the allocator and reset paths showed no sanitizer report.

## 1. Crashes and hangs (the client goes down)

### 1.1 A window title of `""` or `"\0…"` aborts the client
- Reproducers: `empty_title.janet`, `nul_title.janet`.
- Observed (ASan and normal): exit 134, `imgui.cpp:7617: Assertion 'name != NULL && name[0] != '\0'' failed`.
- `draw_window` checks only that the title is a Janet string. A Janet string can be empty, or start with a NUL byte, which C then reads as empty.
- The build has no `NDEBUG`, so every `IM_ASSERT` is a reachable `abort()`. With `NDEBUG` set, the same inputs become silent undefined behaviour instead (see 1.4).
- The lesson: the walker must validate everything ImGui asserts on, not just Janet types.

### 1.2 A window titled `"###"` makes ImGui call its debug break (SIGTRAP)
- Reproducer: `bisect/b7.janet` (also inside `bytes.janet`).
- Observed (ASan): exit 133, "Trace/breakpoint trap".
- `"###"` hashes to window ID 0. That equals the default `g.DebugBreakInWindow == 0`, so `ImGui::Begin` runs `IM_DEBUG_BREAK()` (imgui.cpp:7628).

### 1.3 A button with id `""` and label `"###"` aborts
- Reproducer: `bisect/b4.janet`.
- Observed: `imgui.cpp:11640 ItemAdd: Assertion 'id != window->ID && "Cannot have an empty ID at the root of a window..."'`.
- `igPushID("")` leaves the ID seed unchanged. The `###` in the label then resets the item ID to that seed, which is the window's own ID.

### 1.4 Fresh window titles each frame abort the client after 32768 windows
- Reproducer: `window_leak.janet`: 50 new titles per frame, from a counter.
- Observed (normal build):
  - fine at 400 frames;
  - exit 134 before frame 1000, with `ImVector<ImGuiWindow*>::operator[]: Assertion 'i >= 0 && i < Size'`.
- Cause: `ImGuiWindow::FocusOrder` is a `short` (imgui_internal.h:2833). ImGui never forgets a window, so the 32768th root window wraps it negative.
  - With `NDEBUG` set, the same wrap is an out-of-bounds write in the client heap.
- Before the abort, each title is a permanent `ImGuiWindow` allocated on the C heap, outside the pool.
  - The "memory is bounded by the pool" claim does not cover ImGui state keyed by script data: window names, ids and storage.
  - Control: `window_stable.janet` (50 fixed titles) ran 6000 frames with flat RSS.

### 1.5 `=` or `<` on two equal tuple DAGs hangs the client forever
- Reproducers:
  - `eq_dag_hang.janet` (`=` in `ui`);
  - `sort_dag_hang.janet` (`<`);
  - `v_load_eq_def.janet` and `v_load_eq.janet` (at load).
- The input is two DAGs of 65 tuples each, built from tuples whose two children are the same tuple, 64 levels deep. They are equal but distinct objects.
  - `janet_equals_containers` and the matching compare code traverse every path: 2^64 steps.
  - This runs inside one C call that allocates nothing.
  - The watchdog fires at 16 ms, but nothing checks the interrupt until the call returns, and the pool never fills.
- Observed: killed by the 30 s cap in both the ASan and normal builds, with no output.
- Two cases do not hang:
  - When the result of `=` is unused, the compiler drops the pure op. `v_ui_case.janet`, deleted after the run, returned at once.
  - `eq_probe.janet`, a depth-22 DAG built with `(tuple t t)` instead of `[a a]`, came back fast. I did not find out why; the bracket-built DAGs above hang every time.
- This is the evasion the probe report already found in C builtins (PEG, string/repeat), but through `=`, `<`, `not=`, `case`, `find`, `sort`, and table lookups keyed by tuples. All of these are whitelisted, and removing them is not an option.
- Fixes need a C-side bound:
  - a step counter that panics;
  - or a host that can abandon the VM from another thread. A `longjmp` from a signal is not safe here.
  - Either way, the trust model must admit that a vetted script can still freeze the client.

### 1.6 A shared-subtree tree hangs the walker
- Reproducer: `walk_dag.janet`: 11 tuples, fan-out 8, 10 levels deep, so about 10^9 node visits.
- Observed: the script returns in microseconds, then the client is killed by the 30 s cap inside `ui_tree_draw`.
- The walker limits depth (32) but not total nodes or total children. Nothing watches it.
- A cap on nodes per frame (or on bytes of text drawn) is needed. A ~32-deep DAG also defeats any per-level width check.

## 2. Hitches (the client stalls, then recovers)

### 2.1 A single formatting call overruns the 16 ms budget by about 50x
| Reproducer | What happens | -O2 | ASan |
|---|---|---|---|
| `format_dag.janet` | `string/format "%n"` on a 41-tuple DAG | 829 ms | ≈8.8 s |
| `error_dag.janet` | `(error dag)`; the host's own `report_raise` formats it with `%q` at depth 1024 (`JANET_RECURSION_GUARD`) | 833 ms | ≈8.8 s |
| `intent_dag.janet --click boom` | `janet_host_describe` formats the intent with `%n` (no truncation, depth 1024) | runs to the 32 MiB cap | not run |

- All three end in the 32 MiB cap and a VM reset, so they are one-time stalls per file change, not hangs.
- The host should format script values with an explicit small depth and a byte limit, e.g. `%.4q`, and cap the buffer.

### 2.2 External stalls park a well-behaved UI until its file changes
- Reproducer: `pause.sh` runs `legit_busy.janet` (1.3 ms p50 and 2.0 ms max per frame without pauses; see `legit_busy-normal.log`). It pauses the client 20 times for 30 ms each with SIGSTOP/SIGCONT.
- Observed: "`ui` ran past its 16 ms budget; stopped until … changes". The UI stays gone.
- Cause: the watchdog measures wall time, using `TIME_UTC`, a realtime clock that also jumps when the system clock is set. It parks on the first overrun, with no strike count.
- Any descheduling, swap-in or debugger pause that lands inside `ui` therefore removes the base game's UI for the session.
- This conflicts with "the base game UI must never take the client down". Options:
  - measure thread CPU time;
  - use `CLOCK_MONOTONIC`;
  - require N consecutive overruns before parking;
  - make the base UI exempt from parking: reset and retry instead.
- Related race: if the watchdog fires after `janet_continue` returns but before `watchdog_disarm` runs, a call that finished is still parked.

### 2.3 Compile-time blowup through user-defined macros
- Reproducer: `def_macro.janet`.
- `(def name :macro (fn …))` defines a macro without `defmacro`, because `def` is a special form that honours `:macro` metadata.
- Here the macro returns a 2^24-node code DAG. Load fills the 32 MiB cap in about 0.4 s (-O2) or about 1.3 s (ASan), then the VM resets.
- No escape: the macro runs in the same sandboxed environment. But "only whitelisted macros" is not true, and compile time is C, so the watchdog does not cover it.

## 3. Correctness

### 3.1 The soft limit counts the interrupted fiber's in-flight values as live
- Reproducer: `soft_limit_flap.janet`: 3.5 MiB retained, and a 4.8 MiB temporary each frame that is dead by the frame's end.
- Observed: "`ui` holds 8200 KiB, over the 8192 KiB limit; stopped". The script is parked on its first frame.
- Cause: `stopped_by_limits` collects while `host.fiber`, which is GC-rooted, still holds the interrupted call's stack, including the temporary.
- So the check measures peak working set, not retained heap. Measuring retained heap needs a `janet_fiber_reset` (or dropping the fiber) before the collect.
- Related: `gc_pressure.janet`, 110k small arrays, is reported as "loading was interrupted at the memory limit", while 80k (6.2 MiB live) loads fine.

### 3.2 Whitelisted `seq` and `loop` modifiers fail to compile
- Reproducer: `seq_when.janet`. Observed: "unknown symbol as-macro".
- Affected: `seq` always, and `loop` with `:let`, `:when`, `:unless` or `:repeat`. Their expansions name the symbol `as-macro`.
- `audit_macro` checks only function values in one sample per macro, so it cannot see unresolved symbols.
  - The `loop` sample even uses `:when`, but its expansion was only audited, never compiled.
- The audit should compile each sample in the script environment.

### 3.3 Leaks found by calling the macros as functions, per verb
- Reproducers: `verbs/v*.janet`.
- Only `--` (via `:repeat`) is off the whitelist. It is a pure macro, so this is not an escape.
- Expansions per verb:

| Verb or modifier | Function values in the expansion |
|---|---|
| `:range` | `+ <` |
| `:down` | `- >` |
| `:down-to` | `- >=` |
| `:in` | `in next not=` |
| `:keys` | `next not=` |
| `:pairs` | `in next not=` |
| `:let` | `let` |
| `:unless` | `unless` |
| `:repeat` | `-- >` |
| others | none |

### 3.4 Smaller issues
- **Ambiguous ids.** Button ids are read as C strings, so `:x` and `"x"`, and `"a\0b"` and `"a\0c"`, are the same id to ImGui and to `--click`. Duplicate ids give ImGui id conflicts (`bisect/b3.janet`; no crash).
- **Truncated intents.** `janet_host_describe` cuts intents at 1023 bytes without saying so.
- **Leftover interrupt.** A soft trip during `janet_host_describe` (outside a call) leaves an interrupt pending, which fails the next frame with "interrupted at the memory limit".
- **Misleading message.** "holds 8192 KiB, over the 8192 KiB limit" (`deep_nest.janet`) comes from flooring to KiB. Print bytes, or round up.
- **Unbounded source read.** `read_source` reads any file size with libc `malloc`. The parse loop in `load_script` is C and does not check the watchdog, so a huge all-comment file loads in time linear in its size, without a bound.

## 4. Timing method
- **Load time is never measured.** "script" starts after `janet_host_reload_if_changed`, so reload (up to the 200 ms load budget, about 12 frames) appears in no phase.
- **p99 over 600 frames hides single stalls.**
  - Nearest-rank p99 is the 7th-worst frame. `error_dag` shows `script p99 0.000, max 833`.
  - Frames where `ui` fails record 0 ms for walk and script, which pulls the percentiles down.
  - For hitches, report the max and the count of frames over budget.
- **The forced GC per frame is sound and honest**, because it is timed in its own phase:
  - It resets Janet's interval, so in-frame collection rarely runs and "script" excludes GC.
  - Measured GC: 0.8 ms at 3.5 MiB live (40k arrays), 1.1 ms at 4.6 MiB, and 0.8–1.1 ms at 6.2 MiB (80k), all -O2. ASan is about 6x slower.
  - Its cost scales with live objects up to the soft limit; nothing else bounds it.
  - Read "script" and "gc" together. Don't quote "script" alone.
- **Headless numbers are optimistic.** Xvfb runs at about 2000 frames/s with a warm cache and an identical tree every frame. Desktop numbers at 60 Hz with game work in the frame will be higher.
- **Bulk C under budget runs every frame.** `join_hitch.janet` (6 MiB `string/join`) costs 4.3–4.9 ms per frame and is never stopped. That is legitimate, but it shows that "16 ms" bounds each overrun once, not sustained cost.

## 5. What held
- **No sandbox escape.**
  - `forbidden_symbol`, `try_escape` and `macro_escape` behave as recorded.
  - All `loop` verbs, `defn` with a docstring, `case`, `cond`, `each` and `for` expansions carry only whitelisted functions, except the pure `--`.
  - No fiber, `dyn`, `eval`, OS or file function is reachable as a value.
- **No sanitizer report** in the ASan runs: `cycle_tree`, `deep_nest` (1M-deep chain at load), `deep_nest2` (60k-deep chain marked by the GC each frame and raised once), `bytes` (minus the `###` title), and `bisect/b1,b2,b3,b5,b6,b8,b9`. That covers NULs and invalid UTF-8 in text, `%` directives as data, an empty label, colliding ids, a 1 MB line, an empty keyword tag, and a nested window with its parent's title.
- **Exhaustion and reset are clean** from `ui`, load and intent formatting: `format_dag`, `error_dag`, `def_macro`, `intent_dag`.
  - No value held by C survived a reset into a later frame: the tree root and `has_tree` are cleared, keys are re-bound, and `print_intents` stops after a reset.
- **The allocator and the C/Janet boundary hold up on review.**
  - Accounting is consistent between malloc and free, realloc copies `min(old, new)`, and pinned frees are no-ops.
  - Janet's only raw `free` (`os/realpath`) is compiled out.
  - TLSF's 8-byte alignment is enough for Janet.
  - No `longjmp` crosses an ImGui frame: the walk never allocates, and describing happens after the walk.
- **The cross-thread interrupt is safe.** `janet_interpreter_interrupt` is an atomic increment, and the firing happens under the watchdog mutex, so after `watchdog_disarm` nothing fires into a VM being reset.
- **Remaining gap:** UBSan covers the host's own files only, not `janet.c`, so undefined behaviour inside Janet is not checked.
