---
status: accepted
importance: structural
date: 2026-12-11
read_if:
  - changing what the bundle or results archive prints or records
  - adding a budget or gate on a packaging figure
refs:
  - scripts/trial.sh
  - scripts/bundle-archive.sh
  - scripts/sizes.sh
  - tools/harness/src/sizes.rs
  - AGENTS.md
---

# D-KYQJMLQT7PWN4AUQ The archives' sizes are recorded per code merge, not budgeted

## Context
task/bundle-cost measured the packaging: the bundle archive (61.7 MB packed, 71 % of it debug info), `mise run bundle` (the build's time, then about 8 s), the unpacking (1.6 s) and a view trial's results archive (5.25 MB, under a second). The owner was asked whether either archive's size gets a budget.

## Decision
Neither archive's size has a budget or a gate (the owner, sheet bundle-cost, 2026-12-11). Both are standing figures on the lines their scripts print, and their trend is recorded: for each code merge to main (a records-only `.work/` merge owes none; a code review-fix does) the sizes are kept on the dert shelf as structured data (task/size-trend). The packaging's times are no figures: the bundle's is the build's, the archives' about a second against minutes of trial.

## Why
A size has no player-facing cost to bound it yet, so a budget would only be a number to move; but a size that grows unseen is found late (the unpacked bundle grew from 214 to 241 MiB with nothing flagging it), so a record per merge lets a growth be bisected and traced to its commit after the fact.

## Consequences
A code merge to main records the sizes, a records-only merge does not (AGENTS.md's integrate bullet runs scripts/sizes.sh, whose lines tools/harness/src/sizes.rs alone writes); a budget on either, later, is a change to this decision.
