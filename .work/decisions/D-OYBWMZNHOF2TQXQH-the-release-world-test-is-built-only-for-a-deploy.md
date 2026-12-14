---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you change what the suite or a deploy builds
  - a release-only compile failure of the world tests shows at a deploy
refs:
  - scripts/build.sh
  - scripts/bundle.sh
---

# D-OYBWMZNHOF2TQXQH The release world-test is built only for a deploy's bundle

## Context
The server's optimised world tests (`world-test`) were compiled by every suite run, but the suite never runs them: only a deploy to the reference machine does, from its bundle (suite-lead-time, O1).

## Decision
The release world-test is built only for a deploy's bundle, by `build.sh linux --bundle`, not by the suite (owner, sheet 2026-12-09-suite-lead-time).

## Why
Compiling a binary the suite does not run spends the suite's lead time on nothing it proves. The world tests are measured only on the reference machine, from a bundle, so the build host compiles them only when it makes one.

## Consequences
A compile failure of `world` that only shows in release surfaces at the next deploy, not in CI's suite. A build without `--bundle` leaves no world-test identity, so a stale world-test from an earlier build fails the deploy rather than running.
