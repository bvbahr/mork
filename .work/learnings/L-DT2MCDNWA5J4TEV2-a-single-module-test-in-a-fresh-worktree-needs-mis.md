---
date: 2026-12-27
read_if:
  - you run a module test with cargo in a fresh worktree
  - a module test fails for a missing content set or asset
refs:
  - scripts/content.sh
  - scripts/test.sh
---

# L-DT2MCDNWA5J4TEV2 A single module test in a fresh worktree needs mise run assets first, as setup compiles no content and unpacks no assets

## Observation
`mise run setup` installs the tools and runs the doctor, and neither compiles the content sets nor unpacks the assets. In a fresh worktree a bare `cargo test` of a module test that names a test content set or an asset fails for want of the folder. `mise run test` prepares both by itself, and so does `mise run assets`.

## Why it matters
Run `mise run assets` once in a fresh worktree before running single module tests with cargo. The failure looks like a broken test and is not.
