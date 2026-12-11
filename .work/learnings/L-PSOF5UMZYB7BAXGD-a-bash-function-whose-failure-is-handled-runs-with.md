---
date: 2026-12-11
read_if:
  - writing a shell helper meant to return its failure
  - calling a script helper as f || status=$?
refs:
  - scripts/env.sh#server_start
  - scripts/frames.sh#frames_seat
---

# L-PSOF5UMZYB7BAXGD A bash function whose failure is handled runs with errexit off throughout

## Observation
A bash function called where its failure is handled (`f || status=$?`, `if f`, `f && …`) runs with errexit off for its whole body, under `set -e` and `inherit_errexit` alike: bash suspends errexit for every command inside it, not only the call.

## Why it matters
A helper meant to return its failure, rather than end the script, cannot rely on `set -e` to stop at a failing step; it guards each step whose failure must stop it (`|| return`). Found when the measurement glue's starts began returning their failures to the verdict (task/gate-startup).
