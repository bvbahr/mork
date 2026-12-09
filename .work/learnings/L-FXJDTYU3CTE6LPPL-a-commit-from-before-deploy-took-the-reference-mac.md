---
date: 2026-12-09
read_if:
  - you want to measure an old commit on the reference machine
  - you plan a before/after measurement across a merge
refs:
  - scripts/deploy.sh
  - scripts/bundle-run.sh
---

# L-FXJDTYU3CTE6LPPL A commit from before deploy took the reference machine's lock cannot be measured there, so a before/after A/B is made of variants of the current code

## Observation
Deploy builds and ships the checkout it runs in. A checkout of a commit before 1d6fee58 (task/deploy-lock, 2026-12-09) carries a deploy that takes no measurement lock on the target and a stamp without the power part, so its run there would be neither exclusive nor judged (D-I3IQ65MTM54VNXKW).

## Why it matters
The before side of an A/B there is the current code with the one change undone, built as an uncommitted variant in a worktree of its own (the bundle's provenance names the change's hash). It also isolates the change, which two commits a slice apart do not.
