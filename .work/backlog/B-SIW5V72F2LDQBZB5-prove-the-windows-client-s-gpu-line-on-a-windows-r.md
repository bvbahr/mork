---
created: 2026-12-04
---

# B-SIW5V72F2LDQBZB5 Prove the Windows client's GPU line on a Windows run

## Why
TODO: the need or problem, and who has it.

## Notes
perf. The D3D11 path names the adapter through the swap chain and DXGI; it builds and links but has never run, so the first Windows measurement may still fail its stamp. Run it under wine or on a Windows host and check the line.
- Also unproven on Windows: the D3D11 timer queries and GetThreadTimes as the thread-CPU clock (coarse, per scheduler tick); QueryThreadCycleTime calibrated against the performance counter is the finer option.
