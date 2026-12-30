---
date: 2026-12-28
read_if:
  - you test something that fills a kept table, cell or scratch anew each time
refs:
  - core/src/movement/facets/tests.rs
---

# L-TYWI5662N5I7IFMG A test with fresh state for each case can't see what lingers in state that is used again

## Observation
The cells a body's step gathers are kept and filled again each time. A fault that left some of their planes from the time before passed ten tests, as each made its cells anew. It showed only when the comparison gathered into the same cells again and again.

## Why it matters
Tables and scratch here are sized once and used again (D-PSG42SGCEEZ762OS), so what lingers in them is a fault of its own kind. A test with fresh state for each case can't see it. Let at least one comparison run many different cases through one and the same state.
