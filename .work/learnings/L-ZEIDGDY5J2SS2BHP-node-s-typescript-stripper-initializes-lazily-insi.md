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
uses `FinalizationRegistry`, which the purity denials remove. So the evaluator loads one virtual `.ts` module before it
installs the denials.

## Why it matters
Any reordering of the Worker's start that installs denials first breaks every TypeScript set, with an error that
points at the set rather than the evaluator. It stops being true if Node strips types eagerly, or if the denials stop
removing `FinalizationRegistry`.
