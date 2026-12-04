---
created: 2026-12-04
---

# B-Y4FBBL5DY2JOV4WV A test reading the repo through compile-time CARGO_MANIFEST_DIR ran against a deleted worktree's path

## Why
TODO: the need or problem, and who has it.

## Notes
After the instruments merge, main's tools/assets pin test looked for assets/ under an old agent worktree: a test binary built there was reused from main's build folder. Find how a worktree's build landed in main's MORK_OUT, and read the path at run time (std::env::var) rather than env!.
