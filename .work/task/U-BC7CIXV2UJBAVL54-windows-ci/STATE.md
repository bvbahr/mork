---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - a CI job on a GitHub windows runner runs the cross-built (or natively built) server and a client that joins it, and passes
  - the worldgen golden pin and core's cfg(windows) tests (folders.rs) run on that runner and pass
  - mise run check passes; CI linux and windows green on the branch
---

# task/windows-ci

## Purpose
CI runs the Windows build on a real Windows runner: the server and a headless client join over the real socket path, the worldgen pin, and the cfg(windows) tests.

## Scope
In: one headless visit including the non-ASCII APPDATA check, the worldgen pin and folder tests.
Out: drawing, GPU identification and timer measurements; the Windows world path is undecided (B-QIIXAJKYZDVFKWZY).

## Context & constraints
Hand off the existing Windows cross-build rather than install a second toolchain and rebuild on Windows. This reuses the cached Rust dependencies and the shipping Zig/GNU runtime mix; only the core test binary and compiled content are extra builds. One short-view visit covers both the default Quinn socket and the default player folder, without Wine or a second server.

### Origin
Promoted from backlog: B-62X67LUUJ2HQHUJN Run client and server on real Windows in CI

### Why
Windows was proven only under wine on a plain-UDP path, and the CRT mix of zig's runtime and Rust's Windows target never ran on real Windows. Quinn's default socket path and the msvcrt/UCRT mix need a real run. The stamp refuses a drawing run whose GPU it cannot name, and the D3D11 path that names it has never run, so the first Windows measurement may fail on the instrument rather than the game.

### Notes
CI's windows job only cross-builds. A Windows runner that starts the server and a client, and runs the worldgen pin on the Windows build (D-276Z5EFVMZJ73CIW). Merged from B-AHWO3UGEHHRWSBGY: WORLDGEN_VERSION and the golden pin exist (core/src/world/worldgen.rs), and their Windows run is what is left.
- identity-followups: the wine scenario of a non-ASCII APPDATA (scripts/client-test.sh, MORK_WINE=1) is opt-in, so CI does not run it; a real Windows run would cover the player's folder under APPDATA for real.
- Merged from B-SIW5V72F2LDQBZB5 (perf): the same Windows run proves the D3D11 GPU line the stamp needs (the adapter named through the swap chain and DXGI; it builds and links but has never run), the D3D11 timer queries, and GetThreadTimes as the thread-CPU clock, which advances once per scheduler tick (about 15.6 ms), so the UI supervisor's budget and the ui-script timing are coarse there; QueryThreadCycleTime calibrated against the performance counter is the finer option.
- core/src/folders.rs's cfg(windows) tests run nowhere until Windows runs in CI (task/player-folder).


## Next
Reviewed (merge, STATE and a comment fixed); merge to main, then finalize.

## Evidence
- `env -u MORK_OUT mise run check` passed (34 s of 60).
- [48988989370](https://github.com/bvbahr/mork/actions/runs/48988989370), fff13dea: windows 4m22s with both caches restored; windows-run 6s. Four tests passed (the worldgen pin and all three folder tests). The client logged `joined:` and `visit-result OK`, the server counted one started, one clean, none declined or lost, and the player key was nonempty under the non-ASCII APPDATA. Linux passed check and failed only the unchanged crowd target (42.9 s vs 42.0 s).
- [48990604150](https://github.com/bvbahr/mork/actions/runs/48990604150), 196845b3 with the sized guards: linux 14m26s, windows 3m54s, windows-run 11s, all passed.
- astra review: no Must; merge after STATE and the port comment.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

- [x] process: Update the CI gate in AGENTS.md to include windows-run; retire cross-build-only wording in D-URTLLUTTZOJWYH3K, D-2ALCNHCOIESHETD5 and D-25NNWIRHCCKJBMSL once verified.
- [x] backlog (noted on B-QIIXAJKYZDVFKWZY): Keep the D3D11 adapter, GPU queries and Windows thread CPU clock checks with the Windows rendering work; a headless join does not prove them.
- perf: No game or local suite step changed; local build-windows and MORK_WINE=1 suite preparation also compile the core test executable. CI reuses one cross-build, stages only the required binaries and sets and runs one visit; no Windows performance claim.

## Log
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
- 2026-12-12 Sized the hang guards from the first dispatch; no suite targets changed.
- 2026-12-12 phase execute → finalize
