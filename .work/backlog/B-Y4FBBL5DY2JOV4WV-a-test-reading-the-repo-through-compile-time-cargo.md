---
created: 2026-12-04
---

# B-Y4FBBL5DY2JOV4WV A test reading the repo through compile-time CARGO_MANIFEST_DIR ran against a deleted worktree's path

## Why
A test that reads the repo through env!("CARGO_MANIFEST_DIR") bakes the building checkout's path into the binary, so a binary reused from another worktree's build reads a stale or deleted tree and passes or fails on the wrong files.

## Notes
How a worktree's build lands in main's build folder is L-VZFRS2LFXK5QTIMU. What is left: tools/assets/tests/pin.rs reads the path at compile time; read it at run time (std::env::var) instead.
