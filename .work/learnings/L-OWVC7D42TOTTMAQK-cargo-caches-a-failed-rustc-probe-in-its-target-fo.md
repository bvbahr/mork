---
date: 2026-12-10
read_if:
  - cargo fails in one checkout with 'Current directory is invalid' or fails silently under --quiet, or a script runs cargo in a folder something else may delete
refs:
  - scripts/bundle-run.sh
  - scripts/measure-test.sh
---

# L-OWVC7D42TOTTMAQK cargo caches a failed rustc probe in its target folder

## Observation
cargo records its rustc probe in the target folder's .rustc_info.json, and a probe that failed (as it does when cargo starts in a folder another process deleted) is kept there: every later cargo on that target folder fails, silently under --quiet, until the file or folder is removed.

## Why it matters
One race can break a checkout's builds for good. Keep every cargo a script starts on a target folder of its own run, or in the build folder, never in a folder another run may delete; bundle-run.sh unsets CARGO_TARGET_DIR, so a stand-in run under it names its own.
