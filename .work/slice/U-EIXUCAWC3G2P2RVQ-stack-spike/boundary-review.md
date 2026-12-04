# Stack spike review (spike/stack @ 22ae017)

Reviewer: independent Opus pass, read-only on the spike. Paths are relative to
`spike/stack/` in worktree `agent-a2b8c3bcce9121d44`. Measurements were made in
`/scratch/agent2/mork/build/stack-review/`.

Verdict: the seam works. The block-in-client, ring, abort-on-panic and zig cc
cross-build ideas hold up. But the FFI has one real aliasing UB and two ways to get a
use-after-free through documented API paths. The allocation claim is true but proves
little. The hardest parts of the boundary were never exercised: workers writing into
client blocks, content loading, and real Windows. The stack decision should lock in
the toolchain and the boundary rules, not the runtime shape.

---

## A. UB and crash

### A1. `&mut MorkCore` aliases the `Shared` that runtime threads are using (UB)
- Where: `core/src/state.rs:151` hands the runtime `&'static Shared`, which points into the
  block. Every entry point then makes `&mut *core` over the whole struct, `shared` included:
  `core/src/ffi.rs:47, 66, 73, 80, 87, 101`.
- Failure: a unique borrow of memory that other threads are accessing through `&Shared` at the
  same time. Under Stacked Borrows (Miri's default) this is UB: the `&mut` retag invalidates
  the workers' tags. `MorkCore` is `Unpin`, so rustc also puts `noalias` on every
  `&mut self` method. UnsafeCell and atomics inside `Ring` and `Notify` do not make aliasing
  a `&mut` legal. Nothing visibly breaks today. It is still exactly the kind of latent UB that
  an LLVM upgrade or a new field turns into a heisenbug.
- Fix: never form `&mut` over cross-thread memory. Split the block into
  `struct MorkCore { shared: Shared, api: UnsafeCell<ApiState> }`, give the methods `&self`,
  and reach `ApiState` through `&mut *self.api.get()`. That is sound because only the API
  thread touches it. Or keep `Shared` at a separate offset in the block and reach both
  halves by raw pointer. Add a Miri test of the ring and `Shared` with a mock producer.

### A2. Releasing the session block depends on a fallible queue push (use-after-free)
- Where: `core/src/state.rs:236-249`. `disconnect` returns `QueueFull` *before*
  `detach_session`, so the session stays attached. `client/flow.c:64-65` ignores the result
  and frees the block. The next `pump` then writes a chunk into freed memory through
  `Event::Digest` (`state.rs:282-287`).
- Related: `fail()` (`state.rs:303`) ignores the result of `send_command(Disconnect)`. A full
  command ring leaves the runtime's connection up while the view says `Failed`. Meanwhile
  `client.rs:62` drops any `Connect` that arrives while it waits for `SessionReady`.
- Fix: detach locally and unconditionally. Carry Disconnect in an `AtomicBool` flag or a
  reserved slot, never in a ring that can fill. Give the release of client memory one rule that
  C can read: a `session_released` field in the view. Today ffi.rs:61 says "until disconnect
  returns *or* the view shows the end", which is two rules. Once workers write into session
  slots (see C5), "returns" will no longer be possible without stalling the frame anyway.

### A3. `shutdown` can return while worker threads still use the block
- Where: `core/src/state.rs:167` calls `shutdown_timeout(Duration::from_secs(1))`. The
  `'static` on `state.rs:151` is only true if every worker has stopped by then.
- Failure: tokio's multi-thread workers run on its blocking pool. If a worker is inside a long
  poll when the timeout expires, `shutdown_timeout` returns with the worker still alive and
  holding `&Shared`. C then calls `block_free` (`headless_main.c:51-52`,
  `window_main.c:119-121`) and the worker reads freed memory. That is harmless with today's
  short tasks. With a compute pool on tokio (worldgen, meshing) it becomes likely.
- Fix: join without a timeout (`drop(runtime)`). If a bounded shutdown is wanted, call
  `abort()` with diagnostics when it expires rather than return to C with live threads. Also
  close the QUIC connection before stopping. Today the server learns of the client's
  shutdown only from the idle timeout (`server.rs:76`).

### A4. Misuse is unguarded: re-init, calls after shutdown, a second thread, null
- Double init on a live block: `state.rs:142` calls `write_bytes(0)` over a `Shared` that
  live workers are reading. That is a data race, and the first runtime leaks.
- After `shutdown`, `view.state` stays as it was. `connect` from Closed or Idle then pushes to
  a ring nobody reads and reports `Connecting` forever. `shutdown` never sets a terminal state.
- Single producer and single consumer hold only by convention. A C call from a second thread
  (say, the audio callback) makes two producers on `commands`, which is UB.
- Null handles are dereferenced (`ffi.rs:47-101`). `session_footprint`, `freeze`,
  `disconnect`, `pump`, `view` and `shutdown` are `unsafe extern "C"` without `# Safety`
  docs.
- Fix: keep a lifecycle word in the block (`Live` or `ShutDown`) and refuse calls with
  `BadState` after shutdown. Record the API thread at init in a `thread_local` bool, not
  `thread::current()`, which can allocate, and check it on every call in debug builds. Keep a
  process-global registry of live block addresses so a re-init of a live block is refused.
  Null-check handles and return `BadArgument`. Turn on `clippy::missing_safety_doc`.

### A5. Expected failures panic, and a panic aborts the game
- `core/src/net/client.rs:17` has `expect("a UDP socket can be bound")` on a worker thread.
  A bind refusal (security software, exhausted ports, a sandbox) aborts the whole client.
  `state.rs:138` has `expect` on runtime start, where failing to spawn a thread is an
  expected failure.
- D-WAITJHUJJGGWCIPM says expected failures are result codes. Fix: create the endpoint per
  connect and report `MorkFailure::Connect`, and have `init` return null on runtime failure.
- Minor: the hook is installed only in `mork_core_init` (`ffi.rs:31`). A panic in
  `mork_core_footprint` or `mork_core_worldgen_digest` before init gets the default message.
  It still aborts, with less diagnostics. Install it from every entry point, or in a
  `.init_array` constructor.

## B. Claims that do not prove what they say

### B1. "Core-owned allocations 0 after freeze" holds by construction, so it proves little
- Owner is a per-thread tag (`alloc_track.rs:33-35, 101-104`). Every line of mork code that
  runs on a tokio worker counts as **Runtime**: `client::session`, `read_frame`,
  `Frame::decode/encode`, `Shared::emit`, `tls::client_config` (`vec![ALPN.to_vec()]`,
  `Arc::new`). The real protocol codec, delta decoding and chunk streaming will all live there,
  and would be invisible to the check.
- What the frozen window does on the API thread: ring pop, plus integer worldgen into a slot
  that already exists. That code cannot allocate. 709 pumps of a digest stream is not a
  representative workload: it has no sim, no inputs going out, no variable-size views and no
  content.
- Fix: make Core the default everywhere and mark *third-party* code explicitly. Mark it
  around quinn and rustls entry points, or keep mork logic off tokio entirely so the thread
  tag is honest (see C6). Put the assertion in a cargo test that drives a scripted session,
  per D-PSG42SGCEEZ762OS, not only in the C flow (`flow.c:121`).

### B2. Phase and owner are process-global, so attribution depends on timing and breaks with two cores
- `PHASE` (`alloc_track.rs:37`) is set by the API thread. Runtime allocations land in whatever
  phase is current. Linux session 1 put quinn's 3.1 MB receive buffer in "handshake"
  (run-net.log), while under wine it was about 94 KB.
- D-GB2UEMPM6DXPL7LQ runs single-player as an in-process server. That server shares `PHASE`,
  and any of its threads not started by tokio default to `Owner::Core`
  (`alloc_track.rs:34`). They would fail or pollute the client's frozen check.
- Fix: keep counters per core instance, with the instance tag carried in the thread-local
  owner, and make the phase per instance.

### B3. Counts without live or peak bytes cannot bound the "measured exception"
- `dealloc` is not tracked (`alloc_track.rs:84`) and `realloc` counts the whole `new_size`
  (`:89`). So the report gives a rate, not a footprint. The runtime's heap is already the
  largest memory in the client: about 3 MB, against a 6.6 KB process block and a 17-70 KB
  session block. It sits outside the client's single budget (D-WAITJHUJJGGWCIPM), and nothing
  bounds it.
- Fix: track live and peak bytes per owner. Have `mork_core_footprint` report a declared
  runtime allowance that the client budgets for. An option worth a spike: back the global
  allocator for the runtime with a bounded region inside the process block, and abort with
  diagnostics when it is exhausted. That makes the exception both bounded and client-owned.

### B4. Windows allocates on the API thread where Linux does not, unexplained
- run-windows.log, session 1, handshake: `core 2 allocs (36 bytes)`. Linux shows 0. This is a
  platform-dependent first use inside std or tokio on the API thread. It landed in handshake
  this time; a different flow could put the first use after freeze. Explain it, for example
  with a backtrace-on-alloc debug mode, before claiming zero steady-state allocation on
  Windows.

### B5. The Windows evidence covers wine and the plain-UDP path only
- Every Windows run used `MORK_PLAIN_UDP` (`scripts/servers.sh:11`). That path has no ECN, no
  pktinfo, no USO or URO. Shipping Windows uses quinn-udp's default path, which never ran.
- CRT mismatch: the wrapper drops `-lmsvcrt -lmingwex -lmingw32` (`scripts/zig-cc.sh:17`).
  zig links UCRT: `client.exe` imports `api-ms-win-crt-*.dll` (checked with objdump). Rust's
  `x86_64-pc-windows-gnu` std is built against mingw msvcrt. It works under wine. It has not
  been tested on real Windows.
- Fix: run on a real Windows 10 and 11 box, or a CI runner, before the decision relies on it.
  Make plain UDP an automatic fallback when quinn's socket options fail, not an environment
  variable. Evaluate `x86_64-pc-windows-gnullvm`. That target is llvm-mingw-shaped (UCRT,
  libunwind), matches zig's model, and should make most of the flag stripping unnecessary.

### B6. The worldgen digest proves the build plumbing, not determinism
- Integer-only FNV and lerp in Rust is bit-exact everywhere by language definition, so a
  matching digest shows that both builds link the same code. The real risk in
  D-276Z5EFVMZJ73CIW is floats, FMA and libm, and that is not yet enforced mechanically.
  Add `#![deny(clippy::float_arithmetic)]` on the worldgen module, plus a cross-target digest
  test in the suite.

### B7. Minor: views change contents without a pump
- The comment says "valid until next pump" (`state.rs:83`, `ffi.rs:90`). `connect`,
  `session_begin`, `freeze` and `disconnect` also rewrite `view`. The pointer is stable, so
  nothing breaks. State the rule precisely: any mutating call changes the contents. Keep it
  that way when variable-size views arrive (double-buffer them).

## C. Design risks

### C1. Disconnect is not honoured until the handshake finishes, and then it is misreported
- `client.rs:31-55` does not listen for commands during connect, `open_bi` or the Announce
  read. A Disconnect sent while Connecting waits behind the handshake; against an unreachable
  host that means quinn's idle timeout, about 30 s, stuck in `Closing`. If the handshake then
  succeeds, Announce arrives in `Closing`, `state.rs:271` calls `fail(Protocol)`, and the user
  sees `Failed/Protocol` for their own disconnect.
- Fix: `select!` on commands through every await of the session, with Disconnect meaning
  cancel and emit Closed. Ignore stale Announce events in Closing instead of failing.

### C2. `select!` cancels `read_exact`, which is not cancel-safe, so the first in-session command will corrupt framing
- `client.rs:68-81`. If `next_command` wins while `read_exact` has consumed part of a frame,
  those bytes are lost and the next read is misaligned. Today only Disconnect arrives while
  Active, and it exits the loop. Clients sending tick-stamped inputs (D-GB2UEMPM6DXPL7LQ) is
  the very next feature, and it will hit this.
- Fix: a dedicated reader task per stream, or a framed reader whose buffer persists across
  polls.

### C3. One producer task feeds the event ring
- SPSC is correct only because `drive` is the only task that emits. Several streams,
  datagrams or an in-process server will break that silently. Either one task owns the event
  ring and others feed it through a bounded channel, or the ring becomes MPSC. Make the choice
  a rule.

### C4. Backpressure is a count with a sleep loop
- `EVENTS_PER_PUMP = 16` (`state.rs:28`) caps the client at about 960 events/s at 60 fps,
  whatever their size. `Shared::emit` polls with a 1 ms sleep (`shared.rs:69-72`), and while
  it waits, the select loop cannot process Disconnect. If the client stops pumping (loading
  screen, minimised window), everything stalls.
- Fix: a work budget per pump, a second `Notify` for "space freed" signalled by `pump`, and
  command handling that does not wait behind a blocked emit.

### C5. The hard part of the boundary was never exercised
- In the spike only the API thread touches the session block, and worldgen runs on the main
  thread inside `pump` (`state.rs:284-287`). D-WAITJHUJJGGWCIPM puts heavy work on the core's
  worker pool, with `pump` only merging results. Several pieces are undesigned:
  - workers writing chunk and mesh output into client-owned slots, with per-slot
    state and generation atomics;
  - variable-size outputs (vertex data) needing declared output arenas in the session block;
  - disconnect having to cancel or drain jobs that touch the session block.
- Spike these before the boundary decision is considered proven.

### C6. Threading and determinism
- A multi-thread tokio with 2 workers for one QUIC connection is more than the client needs.
  It blurs the thread budget (D-WAITJHUJJGGWCIPM, 4-core single player) and the allocation
  attribution.
  - Client: prefer a `current_thread` runtime on one dedicated I/O thread.
  - Compute: a separate fixed pool with deterministic partitioning and ordered merges. Never
    use tokio's work-stealing pool for sim work.
- Arrival order into `pump` is nondeterministic. That is fine for the client view (server
  authority). The server sim must consume tick-stamped inputs in a canonical order, not ring
  order. Replays must record events as applied, never re-derive them from the network.
- What C must never do:
  - call the API from more than one thread, or from the audio callback;
  - free or move the process block before `shutdown` returns;
  - free a session block before the core says it is released;
  - call `init` twice on a live block, or call anything except `footprint` or `init` after
    `shutdown`;
  - `fork()` after init;
  - keep a view across a mutating call;
  - stop pumping for long periods without telling the core.

### C7. Content loading has no block
- D-PSG42SGCEEZ762OS sizes pools after mods load. Here the session footprint comes from
  capacities alone (`session.rs:52-61`), before any content exists. The spike never decides
  whether content gets its own footprint step (manifest, then a content block) or a declared
  arena inside the session block. Decide before the world store is written.

### C8. The global allocator ships with the library
- `#[global_allocator]` in `core` (`alloc_track.rs:94`) applies to the server and every test
  binary. It adds two contended atomic RMWs per allocation, and all the counters share one or
  two cache lines. Gate it behind a feature (`alloc-tracking`, on for the client and tests) or
  use per-thread counters.
- Corollary for the decision: the C binary may contain **exactly one** Rust staticlib. A second
  one would duplicate std and the allocator.

### C9. TLS and identity
- TOFU's verifier runs synchronously on a worker during the handshake, so it cannot ask the
  player. The flow has to be: fail the handshake with the fingerprint, show it in the view,
  let the client answer, retry with the pin.
- rustls 0.23 supports raw public keys (RFC 7250) on both sides. That fits server TOFU and the
  client keypair identity (D-PGXHPDFUMPM7NPDX) without X.509 or rcgen.
- `rcgen` is server-only and should leave the client staticlib (`core/Cargo.toml:18`). That
  also removes `time`, `deranged`, `yasna` and `pem` from the client build.
- `ring` has no post-quantum key exchange; that needs aws-lc-rs, and aws-lc-rs makes the
  Windows cross-build harder. Record it as a revisit trigger, not a permanent choice.

## D. Build and maintainability (D-LLHSP6UXEYNJMLBR)

Measured in a clean target dir (`--timings` report:
`/scratch/agent2/mork/build/stack-review/cargo/cargo-timings/cargo-timing.html`):

| step | time |
|---|---|
| `cargo build --release -p mork-core -p mork-server` (Rust only) | 13.6 s |
| then `cargo test --release --no-run` | **13.2 s, recompiles all 41 crates** |
| same, without `panic = "abort"` in the profiles (copied workspace) | **0.9 s** (only the 2 workspace crates) |
| running the 8 tests | 0.14 s |

The critical path is rustls (6.2 s) → quinn-proto (4.6 s) → quinn (1.7 s) → mork-core. tokio
takes 4.0 s, syn 2.2 s, ring 1.9 s plus 0.9 s for its build script, rcgen 1.7 s, deranged
1.3 s.

### D1. Cheapest win: drop `panic = "abort"` from the profiles
- `Cargo.toml:11-15`. Test builds force `panic = unwind`, so every dependency is compiled
  twice. That is half of the "cargo test --release 26.8 s" number, and it doubles for
  each agent worktree.
- Abort is already guaranteed. The hook calls `abort()` before any unwinding starts
  (`panic_hook.rs:35`), and `extern "C"` functions abort on unwind (Rust ≥ 1.81).
- What to keep: a test that asserts the hook is installed by `init`, and the hook installed
  from every entry point (A5).

### D2. The zig cache is in /home
- `~/.cache/zig` is 440 MB in /home, which is nearly full. Set
  `ZIG_GLOBAL_CACHE_DIR=/scratch/$USER/mork/zig-cache` in `mise.toml [env]`.
- zig's content-hashed cache is also what makes the unconditional C recompiles in `build.sh`
  cheap: `sokol_impl.c` hits the cache in 0.2 s. Rely on it knowingly, or add real dependency
  tracking.

### D3. The linker wrapper is workable but brittle
`scripts/zig-cc.sh:10-25` strips flags by exact name. It breaks silently when:
- rustc changes its runtime-library spelling (`-l:libunwind.a`, `-Wl,-Bstatic` groups);
- rustc falls back to an `@response` file when the link line is long. The wrapper cannot see
  inside it, so `-lgcc_s` reaches zig and the link fails. A larger graph (rapier) or a Windows
  host makes this likely.

Fixes: expand `@file` arguments in the wrapper, log every dropped flag, and add a doctor check
that links a hello-world staticlib for both targets. Prefer `windows-gnullvm` (B5), which needs
little stripping. The `--target=*` strip for cc-rs is fine.

### D4. The Linux window build reaches into the host system
- `build.sh:28-29` uses `-idirafter /usr/include -L/usr/lib/x86_64-linux-gnu`. The glibc floor
  still holds: all binaries need at most GLIBC_2.30 (checked with objdump). But the build
  depends on host dev packages for X11 and GL. Make those a `doctor` prerequisite, or vendor
  the headers.

### D5. Fixed costs of a no-op build
- `setup` runs on every build (0.31 s), cbindgen on every build (0.36 s), about 0.14 s mise
  overhead per `mise exec`.
- Generate the header only when `core/src/**` is newer than it. Run `setup` from `doctor`, not
  as a `depends` of `build`.

### D6. Hardcoded paths
- `mise.toml:8-11` hardcodes `/scratch/agent2/...` and a session scratchpad path in
  `SHOT_DIR`. `scripts/build.sh:17` and `env.sh:4` hardcode them too. Use `{{env.USER}}` and
  derive the paths from one variable.

---

## What the stack decision should say

**Lock in** (the spike earned these):
- C17 + sokol client compiled with **zig cc pinned through mise**, for Linux (glibc floor 2.31
  through the zig target, checked by objdump in CI) and Windows. ASan through the system gcc;
  UBSan through zig.
- The Rust shared core as **exactly one staticlib** in the C binary. A cbindgen header (pinned
  ≥ 0.28, mise) generated at build time and never committed. Edition 2024.
- quinn + rustls over a tokio runtime that is **internal to the core**: never visible in the
  API, talking to the API thread only through fixed-capacity queues inside the process block.
- Abort-on-panic through a hook that prints the message, location, thread and a symbolised
  backtrace. Implement it as the hook plus `extern "C"`, **not** as `panic = "abort"` in the
  profiles (D1).
- Linux and Windows cross-built from Linux, one shared linker wrapper. Treat the wrapper as
  an interim measure until `windows-gnullvm` is evaluated.

**State as boundary rules** (these come from the defects found):
- The core never forms `&mut` over memory that a worker can reach. Cross-thread state uses
  `&` with interior mutability (A1). A Miri test covers the queues.
- Client memory is released by one explicit signal in the view, never as a side effect of a
  fallible call (A2).
- `shutdown` returns only after every core thread has stopped, or the process aborts (A3).
- Lifecycle misuse (re-init, calls after shutdown, wrong thread, null) returns `BadState` or
  `BadArgument`, and in debug builds it aborts with diagnostics (A4).
- Expected failures never `expect`/`unwrap`, on any thread (A5).
- C never passes Rust enums into the core. Inputs are integers and get validated.
- Network arrival order never reaches the sim. The sim consumes tick-stamped inputs in a
  canonical order (C6).

**Do not lock in** (unproven or wrong in the spike):
- Multi-thread tokio on the client: prefer a single dedicated I/O thread (C6). The compute pool
  is separate, deterministic and not tokio.
- Per-thread allocation attribution as proof of D-PSG42SGCEEZ762OS. Required instead: owner
  tagging per scope and per instance, live and peak bytes, a declared runtime allowance in
  the footprint, and a Rust test over a representative session (B1-B3).
- `ring` as the permanent crypto provider. Revisit for post-quantum key exchange (C9).
- `MORK_PLAIN_UDP` as an environment switch. Make it an automatic fallback, and treat Windows
  as **unproven until it runs on real Windows** (B5).
- The spike's framing, event count per pump, sleep-polled backpressure, SPSC with one producer
  task, and `AcceptAnyCertificate` (C1-C4, C9).

**Open before the boundary decision counts as proven** (follow-up spikes):
1. Worker-pool jobs writing into client-owned session slots, with variable-size output views
   and cancellation on disconnect (C5).
2. Sizing the content block after mods load (C7).
3. The in-process single-player server: memory blocks, threads, and allocation attribution
   (B2).
4. A real Windows run on quinn-udp's default path, also checking the UCRT/msvcrt mix (B5).
