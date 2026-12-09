---
created: 2026-12-04
---

# B-Y4FBBL5DY2JOV4WV A test reading the repo through compile-time CARGO_MANIFEST_DIR ran against a deleted worktree's path

## Why
A test that reads the repo through env!("CARGO_MANIFEST_DIR") bakes the building checkout's path into the binary, so a binary reused from another worktree's build reads a stale or deleted tree and passes or fails on the wrong files.

## Notes
How a worktree's build lands in main's build folder is L-VZFRS2LFXK5QTIMU. What is left: the tests that read the checkout through the compile-time path: tools/assets/tests/pin.rs, tools/content/tests/support/mod.rs and overlay.rs (sets.rs too, once task/content-sets lands), and core's every_structural_feed_is_in_the_structural_sources (core/src/identity.rs; identity/tests.rs after task/structural-split). Read it at run time (std::env::var) instead, so that each reads the checkout under test; the structural one then fails on a reused binary, whose compiled-in sources are not that checkout's, rather than passing on the tree that built it.
