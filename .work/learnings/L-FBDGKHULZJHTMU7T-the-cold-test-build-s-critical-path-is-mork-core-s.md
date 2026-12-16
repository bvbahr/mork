---
date: 2026-12-16
read_if:
  - you want the Rust build faster
  - you consider a faster linker, a compiler cache or another codegen backend
refs:
  - Cargo.toml
---

# L-FBDGKHULZJHTMU7T The cold test build's critical path is mork-core's unit-test binary at opt-level 2, not the linker or the dependencies

## Observation
On the build host, with full debug info, a cold `cargo test --workspace --no-run` took 117 s, 88 s of it mork-core's
`lib (test)` target compiled at opt-level 2 (D-RST3TMLDWCF77PJZ); the dependencies were done 23 s in, before it
started. Stable Rust already links x86_64 Linux binaries with rust-lld. `cargo --timings` shows it per unit.

## Why it matters
A faster linker, a dependency cache or a codegen backend for the unoptimised crates works around the part that does
not decide the time. What moves it is mork-core's size as one unit (B-VSGIVGFTQQNB42VU), its debug info, which the
dev profile now keeps to line tables, or its opt-level, which the suite holds at 2 (L-RKKO2JQ3ORCVZRN6). Stops being
true when mork-core is split or the profile changes.
