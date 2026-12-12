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
Content is mod-authored code: the evaluator cannot rely on a set leaving nothing behind. Waiting for Workers to exit
would hang the content build on such a set. It stops being true only if sets ran somewhere other than Workers.
