---
created: 2026-12-04
---

# B-SIW5V72F2LDQBZB5 Prove the Windows client's GPU line on a Windows run

## Why
The stamp refuses a drawing run whose GPU it cannot name, and the D3D11 path that names it has never run, so the first Windows measurement may fail on the instrument rather than the game.

## Notes
perf. The D3D11 path names the adapter through the swap chain and DXGI; it builds and links but has never run, so the first Windows measurement may still fail its stamp. Run it under wine or on a Windows host and check the line.
- Also unproven on Windows: the D3D11 timer queries and GetThreadTimes as the thread-CPU clock, which advances once per scheduler tick (about 15.6 ms), so the UI supervisor's budget and the ui-script timing are coarse there; QueryThreadCycleTime calibrated against the performance counter is the finer option.
