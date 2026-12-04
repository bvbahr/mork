# Janet as mork's sandboxed UI-mod layer: verified against source + probe

Sources: `/scratch/agent2/mork/ref/janet` @ v1.43.1-15-g53ca988e. Citations are `path:line` in that tree.
Probe: `/scratch/agent2/mork/janet-probe/` (`probe.c`, `build.sh`, `fuzz.janet`, outputs `run-*.txt`).
Machine: i7-11700KF, gcc 14.2, Linux 6.12.

## Bottom line

Janet can serve as an **embeddable, CPU-bounded, memory-capped** layer for mods the player installs (case a),
if the host does real work around it: a whitelist env with no prototype, sandbox(ALL), a watchdog thread,
a counting arena, a soft memory limit, and a VM reset path. For **server-pushed mods (case b)** it is weaker:
1. C builtins (PEG, string ops) run without interrupt checks, so a script can block the frame for seconds.
2. An allocation failure cannot be recovered in place. The only safe response is to throw the whole VM away.
3. Upstream does not treat sandbox escapes or verifier gaps as security issues (SECURITY.md:11-16).
   The verifier was still getting fixes in Oct–Nov 2026.

## Verdict per claim

### 1. Compile-time feature removal: PARTIALLY confirmed
- The flags are listed in `src/conf/janetconf.h:14-61`. Each one maps to a feature macro in `src/include/janet.h:194-241`.
  Whole modules are wrapped in `#ifdef`: ffi.c:30, ev.c:32, net.c:30, asm.c:33, peg.c:32, filewatch.c:29-30.
  `JANET_REDUCED_OS` gates most of os.c (os.c:32,310-3005), and `JANET_NO_PROCESSES` gates os.c:357-1669.
  Registration is also gated, in corelib.c:1161-1181.
- **The code really is removed.** With the probe flags, `janet.o` text shrank from 755 KB to 574 KB.
  The imports `dlopen socket connect fork posix_spawn execv pthread_create epoll_create1 inotify_init1` all disappeared.
  Core bindings went from 705 to 559. See `envlist.txt` and the nm output in this section.
- **WRONG: `JANET_NO_THREADS` is a dead flag.** It is listed at janetconf.h:38, but `JANET_THREADS` is never defined anywhere in `src/`.
  So the `#ifdef JANET_THREADS` blocks (os.c:82, marsh.c:1311) are always off.
  Threads actually come from `ev/thread` (ev.c:3331) and go away with `JANET_NO_EV`.
- **These cannot be compiled out:** `file/*`, `slurp`/`spit`, `os/exit`, `getline`, `stdout`, `marshal`/`unmarshal`,
  `debug/*`, `fiber/*`, `module/*`/`require`, `eval`, `compile`, `dyn`/`setdyn`.
  - `janet_lib_io` and the other libs are registered unconditionally (corelib.c:1147-1160).
  - The restricted build still imports `fopen64 tmpfile64 open64 exit`.
  - Only the env whitelist (item 3) and the sandbox (item 2) keep scripts away from them.
- The flags must be set **before** the amalgamation is generated (janetconf.h:22-24), because the boot image references cfuns.
  The probe therefore edits the conf in a copied tree and runs `make`.

### 2. Runtime `sandbox`: CONFIRMED, per-VM, irreversible within a VM
- C API: `janet_sandbox(uint32_t)` and `janet_sandbox_assert` (janet.h:2023-2049). Implemented as `flags |= ...` (vm.c:1816-1825).
- There are 21 capability bits, including FFI, FS r/w/temp, NET, SUBPROCESS, ENV, HRTIME, MODULES, SIGNAL, CHROOT, COMPILE, ASM, THREADS, UNMARSHAL, EXIT and LOCALE.
  The `:keyword` mapping is in corelib.c:769-841.
- **Scope:** the flags live in the thread-local `janet_vm.sandbox_flags` (state.h:157, state.c:34), so they are per-VM.
  Threads that `ev/thread` spawns inherit them (ev.c:3212, 3374).
- **Lifetime:** a VM can never clear its own flags. Only `janet_init` resets them to 0 (vm.c:1772).
- **Scope of enforcement:** the bits are checked only at specific cfuns. For example, COMPILE gates only the `compile` cfun (compile.c:1324), not `janet_compile`.
  Nothing checks bits for `debug/*`, `fiber/*`, `marshal` or `dyn`. **The sandbox is a backstop. The env whitelist is the real boundary.**
- **Tested:** with `slurp` and `unmarshal` deliberately whitelisted, both fail with "operation forbidden by sandbox".

### 3. Hand-built env, no prototype: CONFIRMED as the boundary, with one real leak class
- Symbols resolve only through `env` and its prototype chain (util.c:845-850, compile.c:295,342).
  An unknown symbol is a compile error. Method calls resolve only on tables and abstracts (vm.c:366-378).
- **Tested:** each of these escape attempts was a compile error ("unknown symbol"): `os/exit`, `file/open`, `slurp`, `dyn`, `setdyn`, `require`,
  `eval`, `compile`, `asm`, `unmarshal`, `fiber/new`, `fiber/getenv`, `debug/stack`, `root-env`, `print`.
- **Leak class 1: macros are reachable as values, and their expansions embed core function values.**
  - `(def m defn)` returns `:function`.
  - The `try` expansion contains `<cfunction fiber/new>` and `<cfunction fiber/status>`. The probe extracted `fiber/new`
    with `(get (get (get (m 1 '([e] e)) 1) 1) 0)`. Result: `<cfunction fiber/new>`.
  - Rule: whitelist a macro only after auditing its expansion. `defn`, `let`, `each` and `for` embed only `next`, `in` and `not=`.
- **Leak class 2: shared mutable env.** Any top-level `def` writes into the env table.
  Give each mod its own env table whose prototype is a shared, frozen whitelist table.
- **Bytecode:** `asm` and `unmarshal` both run `janet_verify` (asm.c:803,815; marsh.c:1066, verifier at bytecode.c:1772).
  Unmarshalled fibers are frame-checked (marsh.c:1078ff).
  - From scripts, `unmarshal` is always called with flags 0, so no unsafe pointers or cfunctions get through (marsh.c:1743).
  - Upstream itself says not to expose unmarshal to untrusted input (SECURITY.md:11-13).
  - The verifier had out-of-range fixes very recently: 8132a736 (2026-10-24), 42afbe81 (10-28), 9538ed2a (11-01), 5ba19501 (11-04).
  - Treat it as maturing, not sufficient. **Never whitelist `asm`, `unmarshal`, `compile`, `eval` or `debug/*` for mods.**
- Mutation smoke-fuzz (ASan+UBSan janet; mutated `marshal` bytes and mutated `disasm` bytecode; accepted functions single-stepped ≤2000 instructions):
  - Coverage: 96 seeds × 50k iterations. The verifier rejected 3.05 M mutants. 1.05 M were accepted and run under a 20 ms interrupt (`fuzzhost.c`).
  - **No ASan memory errors.**
  - **14 seeds hit UBSan: shift by an out-of-range count** in `JOP_SHIFT_*` (vm.c:866-878).
    This is reachable from plain source too: `(blshift 1 100)` and `(brshift 1 -27)`.
    It is UB, not a memory corruption. Report it upstream, or keep `blshift`/`brshift`/`brushift` off the whitelist.
  - This is a smoke test, not coverage-guided fuzzing. It proves only that there is no shallow crash.

### 4. CPU limit: CONFIRMED for bytecode, WRONG for C builtins
- `janet_interpreter_interrupt(JanetVM*)` is an atomic increment of a counter (state.c:63-71), so it is safe to call from another thread.
  It can be compiled out with `JANET_NO_INTERPRETER_INTERRUPT` (vm.c:114-122).
- The VM checks the counter only at:
  - backward jumps (vm.c:889-924, the `DS<=0` and `ES<=0` cases)
  - `CALL` (vm.c:1117), `TAILCALL` (1157) and `RESUME` (1204).
- The fiber is suspended with `JANET_SIGNAL_INTERRUPT` (= USER8, janet.h:457), and `janet_continue` returns that signal to the host.
  The host must call `janet_interpreter_interrupt_handled` once per increment. The counter stays raised until it does.
- **Tested (50 ms watchdog, 1 ms after the deadline at most):**

  | Script | Result |
  |---|---|
  | `(while true)` | stopped at 50.1 ms |
  | counting loop | stopped at 50.1 ms |
  | infinite tail call | stopped at 50.1 ms |
  | looping macro at compile time | compile error at 50.1 ms |
  | deep recursion | interrupted at ~75 ms (ASan) after the stack grew to 66 MB; in the -O2 build it hit the arena hard cap first |
  | deep recursion with `fiber->maxstack = 16384` | clean "stack overflow" error in 0.4 ms |

- **Evasion through C builtins:** these never check the interrupt, so they overrun the budget.
  - Exponential PEG backtracking (`S <- "a" S "b" / "a" S "c" / ""`):
    - -O2 build: n=18 took 11 ms, n=20 45 ms, n=22 179 ms.
    - ASan build: n=22 took 1.8 s, and in an earlier run n=24 took 16 s.
  - The PEG depth guard (peg.c:171) limits recursion depth, not time.
  - `string/repeat` of 100 MB took 153 ms.
- **Interrupt masking:** `fiber/new` with `:r`, `:u` or `:a` masks USER8 (fiber.c:500, fiber.h:47 `MASK_USER 0x3FF0`).
  The probe tested this with the leaked `fiber/new`:
  - `(resume (fnew loop :r)) :survived` returned **ok `:survived`**. The child was stopped, but the parent swallowed the signal.
  - `(while true (resume (fnew loop :a)))` was **interrupted**. The counter stays raised, so the parent's own back-edge or RESUME suspends too.
  - So masking cannot extend runtime, but the host must decide "stopped" from its own watchdog flag, not from the return signal.

### 5. Memory: allocator hook CONFIRMED (compile-time only), OOM is fatal, sizes are int32-bounded
- `janet_malloc/realloc/calloc/free` are macros you can override (janet.h:2402-2416; example at janetconf.h:63-68).
  With `-DMORK_ARENA`, `janet.o` has **zero** malloc-family imports.
  The only raw `free` left in the sources is os.c:2717, which is compiled out by REDUCED_OS.
  There is **no per-VM allocator.** The hook is process-global. Per-VM routing would have to go through a thread-local in the host.
- The default `JANET_OUT_OF_MEMORY` prints and calls `exit(1)` (janet.h:418-420).
  **Turning it into `janet_panic` is unsafe.** Objects are linked into the GC list before their fields are filled.
  For example, `janet_table_init_impl` sets `table->data` only after a successful allocation (table.c:45-58).
  A script `try` could catch the panic and keep running on a heap that has half-built objects.
- **Sizes:** buffer, string and array lengths are `int32` (buffer.c:118-126; string.c:215-218; array.c:33-37).
  - `(buffer/new-filled 1e12)` and `(string/repeat "x" 3e9)` fail cleanly with "expected 32 bit signed integer".
  - A single call can still ask for about 2 GiB (`buffer/new-filled 2e9`) or about 16 GiB (`array/new-filled 2e9`, 8-byte values).
- **Soft-limit design, built and tested in `probe.c`:**
  - Fixed 256 MiB mmap arena with power-of-two classes and ASan poisoning.
  - Crossing the soft limit (32 MiB above baseline) calls `janet_interpreter_interrupt(NULL)` once.
  - Hitting the hard cap calls `mork_oom`, which `longjmp`s to the host. The host never re-enters that VM state:
    it does `janet_vm_load(pristine)` (a zero `JanetVM` saved before `janet_init`) plus `arena_reset_to_mark()`, then `janet_init` again.
- **Results (ASan clean):**

  | Script | Result |
  |---|---|
  | Retained `array/push` loop | interrupted at 34 MB live (127 ms). Live stays 33 MB after GC, so the policy unloads the mod |
  | Garbage-only loop | GC keeps it at ~1.4–6 MB; only the CPU watchdog stops it |
  | `buffer/new-filled 1e8` | succeeds (128 MB class); soft limit trips |
  | `buffer/new-filled 2e9` | hard cap, VM reset, next run ok |
  | `array/new-filled 2e9` | hard cap, VM reset, next run ok |

  - Lesson: the soft limit cannot stop a single giant request. The hard-cap reset path is required, not optional.
  - Lesson: my toy class allocator also hit the hard cap once through **fragmentation**: a 100 MB request came after a 64 MB stack was freed.
    A real arena needs coalescing (TLSF-style).
- **Teardown:** `janet_deinit` returned **every byte** in all 3 cycles (leaked 0 B).
  - deinit took 0.06 ms; init + core env + mod env took 0.6 ms (-O2).
  - The VM plus core env costs 1.4 MiB, and the core env stays GC-rooted (corelib.c:1417-1419).
  - `janet_init` does not reset every field (for example `gc_suspend`), so restoring the pristine snapshot before re-init is required after a longjmp.

### 6. GC: CONFIRMED stop-the-world, non-incremental mark and sweep
- `janet_collect` marks and sweeps everything in one go (gc.c:578-611).
- It is triggered at VM instruction boundaries when `next_collection >= gc_interval` (vm.c:93-94).
  The default interval is 4 MiB (vm.c:1754) and it auto-raises with heap size (gc.c:588-590).
- Knobs:
  - `janet_collect` and `janet_gclock`/`janet_gcunlock` (janet.h:1931-1941).
  - `gcsetinterval` and `gccollect`, which exist only as cfuns (corelib.c:551-580). There is no C setter for the interval.
- Measured pause, -O2, median of 7 (`run-gc-fast.txt`; ranges cover two quiet runs); heap = N MiB of small tables, each with a string, plus 1.4 MiB VM/core:

  | Live mod heap | Tables | Median pause |
  |---|---|---|
  | 0 MiB | 0 | 0.10 ms |
  | 1 MiB | 2.6 k | 0.24 ms |
  | 4 MiB | 10 k | 0.7–1.0 ms |
  | 16 MiB | 42 k | 4.2–5.8 ms |

  The ASan build is about 6x slower. The cost scales with object count. A 1–4 MiB UI heap fits a frame budget if collected at frame end.

### 7. Threading: CONFIRMED thread-local VM
- `JANET_THREAD_LOCAL JanetVM janet_vm` (state.c:34) and the GC temporaries (gc.c:48-49) are thread-local.
- `janet_vm_save`/`janet_vm_load` (state.c:50-56) allow several VMs on one thread, e.g. one per trust domain.
- Running on the main thread is fine as long as:
  - all calls stay on that thread;
  - only `janet_interpreter_interrupt(vm)` comes from the watchdog thread, which is atomic;
  - C stack depth stays bounded by `JANET_RECURSION_GUARD` 1024 (janet.h:296), which covers nested `janet_call`, compile, marshal and GC mark.
- A top-level panic with no handler calls `exit()` or `pthread_exit()` (capi.c:47-66).
  Always enter Janet through `janet_continue`/`janet_pcall`, or define `JANET_TOP_LEVEL_SIGNAL`.

### 8. Other findings
- **C API ergonomics:**
  - `JanetReg` + `janet_cfuns_prefix(env, "ui", regs)` adds `ui/text`, `ui/button` and so on to a chosen env.
  - Abstract types are a C struct of callbacks (janet.h:1310-1326). The probe's `ui/widget` with `get` works via `(get w :id)`.
  - Errors from a cfun are `janet_panic*`. `janet_pcall`/`janet_continue` return a `JanetSignal` (vm.c:1724-1741).
  - A Dear ImGui wrapper is mechanical: one cfun per call, with ids as integers, not owning abstracts.
    A hard reset skips finalizers, so abstracts must not own host resources.
- **Hiccup-style DSL:** a pure-data form (`[:window {:title "x"} [:button "ok"]]`) needs no macros, and a trusted C walker can interpret it.
  Mod-defined macros run at compile time under the same watchdog (tested).
- **Fuzzing and CI:**
  - OSS-Fuzz harnesses: `test/fuzzers/fuzz_{asm,compile,dobytes,dostring,fiber,peg,unmarshal}.c`, plus `tools/afl`.
  - CI runs the test suite under `-fsanitize=address,undefined` (.github/workflows/test.yml:24-34).
  - 64 commits mention fuzz, crash, overflow or OOB fixes.
  - There are no CVE entries. Security reports go through GitHub issues by default (SECURITY.md).

## Recommended embedding recipe for mork
1. **Build:** a copied janetconf with `JANET_NO_{DYNAMIC_MODULES,PROCESSES,ASSEMBLER,NET,EV,FILEWATCH,FFI,FFI_JIT}` and `JANET_REDUCED_OS`.
   Generate the amalgamation from it. Drop `JANET_NO_THREADS`, which does nothing.
   Optionally use `JANET_NO_PEG` (removes the main CPU evasion) and `JANET_STACK_MAX 16384`.
2. **Allocator:** `janet_malloc` & co go to the frozen script pool, and `JANET_OUT_OF_MEMORY` goes to a host longjmp.
   The pool must be a coalescing allocator with a count of live bytes. Save a pristine `JanetVM` with `janet_vm_save` before `janet_init`.
3. **Env:**
   - Call `janet_core_env(NULL)` once and copy an audited whitelist (pure functions plus audited macros) into a table with no prototype.
   - Add the `ui/*` cfuns. Give each mod a child env whose prototype is that table.
   - Then call `janet_sandbox(JANET_SANDBOX_ALL)`.
4. **Run:** compile and run each chunk via `janet_compile` + `janet_fiber` + `janet_continue`.
   Set `fiber->maxstack` and keep a watchdog deadline per frame or callback. On a fire, call `_handled` and abandon the fiber.
   Use the watchdog flag as the authority, not the return signal.
5. **Memory policy:**
   - Soft limit: interrupt. After a run, `janet_collect`. If live is still above the soft limit, unload the mod.
   - Hard cap: discard the VM (pristine load + pool reset + re-init). Re-init is 0.6 ms.
6. **GC:** call `janet_collect` at frame end, or every N frames. Keep mod heaps ≤4 MiB, which is about 0.7–1 ms.

## Residual risks
- **(a) Player-installed mods:** acceptable.
  - Worst case is a hitch: the C-builtin overrun (PEG or bulk string ops, hundreds of ms to seconds).
  - A hard-cap VM reset loses UI state.
  - A memory-safety bug in Janet is equivalent to running a native plugin the player chose.
- **(b) Server-pushed mods:** weaker.
  - Any VM memory-safety bug becomes remote code execution on the client.
    Upstream does not treat verifier or sandbox bugs as security issues, and verifier gaps were fixed weeks ago.
  - A server can freeze clients through C builtins. Mitigation: remove PEG and wrap the string ops in host versions with size caps.
  - A real exploit would need a bug reachable from the whitelisted surface, which is small: no asm or unmarshal.
  - For (b), prefer mods that are data-only (a hiccup tree interpreted by C), or run the VM in a separate process.

## Janet vs Luau (only where evidence speaks; Luau side from its public docs, not verified in this probe)
- **CPU:** both rely on a host interrupt checked at loop back-edges and calls. Luau's `interrupt` callback runs in-VM with a state argument; Janet needs a flag set from another thread.
  Both have the C-builtin blind spot.
- **Memory:** Luau takes a per-state allocator (`lua_newstate(allocf, ud)`), and allocation failure is a catchable `LUA_ERRMEM`.
  Janet has one global compile-time hook and a fatal OOM, so recovery means a VM reset (shown to work here).
- **GC:** Luau's GC is incremental with tunable steps. Janet's is full stop-the-world (4–6 ms at 16 MiB / 42k tables here).
- **Sandbox model:** Luau is designed for untrusted Roblox scripts (read-only globals, no bytecode loading from scripts).
  Janet's model is a whitelist plus a backstop flag, and upstream explicitly declines a security posture.
- **Language fit:** Janet's macros and data literals fit a hiccup DSL. Luau needs a C++ toolchain, which the client already has via Dear ImGui.

## Reproduce
```
cd /scratch/agent2/mork/janet-probe
rsync -a --exclude .git ../ref/janet/ janet-mork/   # edit janet-mork/src/conf/janetconf.h (flags + MORK_ARENA block)
make -C janet-mork -j16                            # -> build/c/janet.c, build/janet.h
sh build.sh                                        # probe-asan (ASan+UBSan -O1), probe-fast (-O2)
./probe-asan > run-asan.txt; ./probe-fast > run-fast.txt; ./probe-fast gc > run-gc-fast.txt
./fuzzhost fuzz.janet SEED 50000                   # ASan host over the default amalgamation, watchdog-bounded calls
```
