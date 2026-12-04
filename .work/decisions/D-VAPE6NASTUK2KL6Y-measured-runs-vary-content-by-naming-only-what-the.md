---
status: accepted
date: 2026-12-04
read_if:
  - you add a run or test that needs content other than the shipped
refs:
  - scripts/content-variant.mjs
  - scripts/env.sh
---

# D-VAPE6NASTUK2KL6Y Measured runs vary content by naming only what they change

## Context
The smoke needed a small view and frame-far the old 9-chunk view; the first cut copied the whole client file to change one value, and nothing kept the copy in step.

## Decision
A content variant names only the values it changes, is derived from the shipped content when a run starts, and is refused if it names a value the content lacks.

## Why
A copy drifts silently; a variant that names only its difference always measures the shipped content with that one change, and a renamed value fails it at once.

## Consequences
No run or test keeps a copied content file; deriving a variant needs node where the run starts, so a bundle carries its variants already derived.
