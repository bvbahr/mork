---
created: 2026-12-10
---

# B-3IAUGL2CP436LRAN Two worktrees' suites share the measurement glue's run folder

## Why
Two worktrees' `mise run test` at once share $MORK_BUILD/<hash>/run/measure-test, and each fake deploy tramples the other's, so the measurement glue fails for both (budget_run_measures: 'client-test' is not one of bundle-run.sh's runs). Give scripts/measure-test.sh a work folder of its own run (mktemp under the build), or hold a suite lock over it.

## Notes
From task/content-fetch. A sibling of B-Y3PR7WZVAVYG7LW5 (the fixtures' fetch racing between worktrees). Matters more on deb15, where three coders' suites overlap.
