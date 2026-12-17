---
status: accepted
date: 2026-12-17
read_if:
  - you change how integrate decides a merge was tested
  - integrate refuses for want of --local-gate or --reuse-ci
refs:
  - tools/harness/src/integrate/mod.rs
  - scripts/integrate.sh
---

# D-DOPSLJLRFM5PMA55 A code merge states how it was tested: the lead's local gate or a reused green branch run

## Context
Every integration ran the whole suite twice for one tree: once on the lead's checkout and again in CI on the branch. The owner adopted reusing an identical tree's result (drive-calls/2026-12-17-suite-cost, reuse-identical).

## Decision
A code merge names its evidence: `--local-gate` is the lead's word that the local gate passed on the squash, `--reuse-ci` has integrate find a green branch run whose tested tree equals the squash's. Neither or both is refused before anything is written, and a rerun keeps the first run's choice. The drive log commit must be a single-parent child of the gated merge, so no untested history reaches origin with it.

## Why
Integrate cannot see the lead's run, so silence would read as tested; making the choice explicit keeps the lead accountable without a second suite run. Matching by tree, not by commit, lets a squash reuse its branch's run. A first-parent-only check was rejected: a merge commit could carry an untested second parent.

## Consequences
One suite run per merge instead of two. A lead that skips both the gate and a branch run has nothing to pass. The shared dev-drive skill's wording about always running the local gate is now one of two ways.
