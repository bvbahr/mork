---
date: 2026-12-12
read_if:
  - changing how the content evaluator ends its Workers
  - the evaluator hangs after every set has reported
refs:
  - tools/content/evaluate.mjs
---

# L-VVEQMUKORYQA2Q3U A content Worker with a live timer keeps Node alive after posting its result

## Observation
A set's code can leave a timer running in its Worker; Node then keeps the Worker, and so the evaluator, alive after the
set has posted its result. The evaluator therefore ends each Worker itself once it has the result, rather than
waiting for it to exit.

## Why it matters
Authored content sets and test fixtures run as TypeScript in Node Workers at build time (simulation mods themselves are JSON data, never executable code, D-KLDRXVXUNT5YLWRL). Terminating each Worker once its result arrives is a build-time slip guard so a stray timer in an authored set or fixture cannot hang the content build. It stops being true only if sets ran somewhere other than Workers.
