---
date: 2026-12-04
read_if:
  - you write a shell check over a binary or a pipeline
  - you test a panic hook or crash log
refs:
  - scripts/glibc-floor.sh
  - tools/harness/src/run/client_test.rs
---

# L-MVCDRJGC2CP2SOMY Some checks can only fail silently or be proven from outside the process

## Observation
A failing command at the head of a shell pipeline passes unless pipefail catches it, so readelf on an unreadable binary let the glibc check pass. An aborting panic hook cannot report from inside the process; only a test that survives proves the log stayed empty, and only a crash scenario run from outside proves it is written.

## Why it matters
Both produce green checks that guard nothing.
