---
created: 2026-12-11
---

# B-L6DFM4FIGSZDCETQ A profile's host and CPU model read unknown on Windows

## Why
A profile names the machine it came from, but on Windows its host and CPU model read unknown: `core/src/machine.rs` reads them from /proc. A Windows player's profile then cannot say what made it.

## Notes
- slice/perf-hud (U-GEEC7FCEUHFLLWEH). The harness reads the same parts on Linux (`tools/harness/src/machine.rs`).
