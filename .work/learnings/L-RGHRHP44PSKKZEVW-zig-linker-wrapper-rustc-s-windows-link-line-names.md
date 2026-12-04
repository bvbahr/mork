---
date: 2026-12-04
read_if:
  - a Rust static library fails to link through zig cc
  - you change rustc, the Windows target or the linker wrapper
refs:
---

# L-RGHRHP44PSKKZEVW zig linker wrapper: rustc's Windows link line names libraries zig lacks

## Observation
rustc's Windows GNU target names mingw runtime libraries that zig does not ship. A linker wrapper between rustc and zig drops them and adds the unwinder. The unwinder is also needed on Linux, because Rust's std wants unwind symbols even when panics abort.

## Why it matters
The wrapper strips flags by exact name, so it fails silently when rustc changes a spelling or moves a long link line into a response file.
