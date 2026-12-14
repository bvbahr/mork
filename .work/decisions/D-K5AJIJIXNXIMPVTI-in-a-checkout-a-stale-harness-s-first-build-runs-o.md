---
status: accepted
importance: structural
date: 2026-12-09
read_if:
  - you call the harness before taking MORK_MEASURE_LOCK
  - you change how test.sh or deploy.sh take or ask about the measurement lock
refs:
  - scripts/env.sh#harness
  - scripts/test.sh
---

# D-K5AJIJIXNXIMPVTI In a checkout a stale harness's first build runs outside the builds' shared hold of the measurement lock

## Context
In a checkout the harness runs through `cargo run -p` until test.sh has built it and named the binary in `MORK_HARNESS`, and always outside the suite, a deploy from a checkout among them, so a stale harness is built by a script's first call. Builds hold MORK_MEASURE_LOCK shared, but test.sh and deploy.sh ask how the lock is held (`harness lock-held`) before they take it, and a shared hold would wait behind a caller's exclusive one, the very case they ask about in order to refuse it.

## Decision
That first build, when test.sh or deploy.sh find the harness stale, is the one build outside the builds' shared hold of MORK_MEASURE_LOCK; test.sh's own harness step builds under the hold. A harness that did not build fails loudly: `lock-held` is assigned before it is compared, and `measured` exits 0 or 1 alone, any other status read as "the harness did not run".

## Why
Taking the shared hold for that build would wait on the exclusive hold the call is meant to detect. The crate needs libc and serde_json and builds in seconds (cold 3.9 s on the reference machine), so one short build outside the hold costs little.

## Consequences
The exception is written at env.sh's `harness` and at test.sh's harness step. A new caller that asks about the lock before taking it inherits the exception and says so beside the call.
