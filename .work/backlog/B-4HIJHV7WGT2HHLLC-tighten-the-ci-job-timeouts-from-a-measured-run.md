---
created: 2026-12-04
---

# B-4HIJHV7WGT2HHLLC Tighten the CI job timeouts from a measured run

## Why
CI is the suite now (D-SC4FSQVV67QKFLLA), and both jobs keep the 15-minute timeout set before any run existed, so a hung job holds a runner for 15 minutes before it fails. A timeout a margin over the real run fails a hang in minutes.

## Notes
perf. The first green GitHub run (47376804089) took 2.5 min for linux and 1.8 min for windows cold. Measure a warm run (rust-cache restored), then set each timeout to a margin over it. The same pass can quiet zig's deprecated linker-optimization warning. (actionlint is already jactionlint.)
