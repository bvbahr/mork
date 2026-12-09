---
created: 2026-12-04
---

# B-62X67LUUJ2HQHUJN Run client and server on real Windows in CI

## Why
Windows was proven only under wine on a plain-UDP path, and the CRT mix of zig's runtime and Rust's Windows target never ran on real Windows. Quinn's default socket path and the msvcrt/UCRT mix need a real run. The stamp refuses a drawing run whose GPU it cannot name, and the D3D11 path that names it has never run, so the first Windows measurement may fail on the instrument rather than the game.

## Notes
CI's windows job only cross-builds. A Windows runner that starts the server and a client, and runs the worldgen pin on the Windows build (D-276Z5EFVMZJ73CIW). Merged from B-AHWO3UGEHHRWSBGY: WORLDGEN_VERSION and the golden pin exist (core/src/world/worldgen.rs), and their Windows run is what is left.
- identity-followups: the wine scenario of a non-ASCII APPDATA (scripts/client-test.sh, MORK_WINE=1) is opt-in, so CI does not run it; a real Windows run would cover the player's folder under APPDATA for real.
- Merged from B-SIW5V72F2LDQBZB5 (perf): the same Windows run proves the D3D11 GPU line the stamp needs (the adapter named through the swap chain and DXGI; it builds and links but has never run), the D3D11 timer queries, and GetThreadTimes as the thread-CPU clock, which advances once per scheduler tick (about 15.6 ms), so the UI supervisor's budget and the ui-script timing are coarse there; QueryThreadCycleTime calibrated against the performance counter is the finer option.
- core/src/folders.rs's cfg(windows) tests run nowhere until Windows runs in CI (task/player-folder).
