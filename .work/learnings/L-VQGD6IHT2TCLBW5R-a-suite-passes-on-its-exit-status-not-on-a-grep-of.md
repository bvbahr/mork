---
date: 2026-12-05
read_if:
  - you judge whether a test run passed
refs:
  - scripts/test.sh
---

# L-VQGD6IHT2TCLBW5R A suite passes on its exit status, not on a grep of its output

## Observation
A coder judged the suite passing by grepping its output for failure markers, while the world binary aborted intermittently on an overflow in a diagnostic print. Two plain runs by a reviewer failed at once.

## Why it matters
A suite passes only on its exit status, run to the end; an abort can print none of the markers a grep looks for.
