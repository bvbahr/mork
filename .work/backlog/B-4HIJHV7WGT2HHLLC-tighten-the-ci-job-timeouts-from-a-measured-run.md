---
created: 2026-12-04
---

# B-4HIJHV7WGT2HHLLC Tighten the CI job timeouts from a measured run

## Why
TODO: the need or problem, and who has it.

## Notes
perf. The first green GitHub run (47376804089) took 2.5 min for linux and 1.8 min for windows cold; both jobs keep the 15-minute timeout set before any run existed. Measure a warm run (rust-cache restored), then set each timeout to a margin over it. The same pass can move actionlint to jactionlint, which mise now marks deprecated, and quiet zig's deprecated linker-optimization warning.
