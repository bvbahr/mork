---
date: 2026-12-12
read_if:
  - changing the content evaluator's purity denials or its Worker start
  - a .ts set fails in its Worker with FinalizationRegistry denied
refs:
  - tools/content/evaluate.mjs
---

# L-ZEIDGDY5J2SS2BHP Node's TypeScript stripper initializes lazily inside a Worker, after the purity denials would block it

## Observation
Node's built-in type stripper (amaro, Node 26) sets itself up on the first `.ts` module a Worker loads, and that setup
uses `FinalizationRegistry`, which the purity denials remove. The evaluator first met this by loading one virtual `.ts`
module in each Worker before installing the denials. It now strips every module's types once in the main thread
(`stripTypeScriptTypes`), where no denial applies, and the Workers load JavaScript only.

## Why it matters
A Worker that strips types itself must do so before the denials, or every TypeScript set fails with an error that
points at the set rather than the evaluator. It also pays the stripper's start-up, about 35 ms of CPU a Worker, which
is why the main thread strips. It stops being true if Node strips types eagerly, or if the denials stop removing
`FinalizationRegistry`.
