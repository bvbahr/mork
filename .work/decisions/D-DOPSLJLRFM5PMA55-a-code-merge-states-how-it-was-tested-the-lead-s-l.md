---
status: accepted
importance: structural
date: 2026-12-17
read_if:
  - you change how integrate decides a merge was tested
  - integrate refuses a merge for want of a gate
  - you change what mise run gate notes or what counts as the same code
refs:
  - tools/harness/src/integrate/mod.rs
  - scripts/integrate.sh
  - scripts/gate.sh
  - tools/harness/src/integrate/gate.rs
---

# D-DOPSLJLRFM5PMA55 A code merge is one whose code passed: a noted gate or a reused green branch run

## Context
Every integration ran the whole suite twice for one tree: once on the lead's checkout and again in CI on the branch. The owner adopted reusing an identical tree's result (drive-calls/2026-12-17-suite-cost, reuse-identical).

## Decision
A code merge is pushed only when its code passed, shown by what `integrate` can read (owner, 2026-12-27, U-AS4HAGDICHFKCKVN). `mise run gate`, run in the branch's worktree without the lock on main, notes the full id of a clean commit that passed check, analysis and test; `--reuse-ci` takes a green branch run instead. The same code means the same tree with the top-level `.work/` left out, which nothing built or tested reads. This replaces `--local-gate`, the lead's word (2026-12-17). A commit already on origin is judged like any other unless `integrate`'s own record, written before it first pushed it, says it was: a push by hand is no gate. The drive log commit must be a single-parent child of the gated merge, so no untested history reaches origin with it.

## Why
The lock on main is held for the merge alone when the suite runs before it, and records that other leads land meanwhile must not make the run stale. A note says what a flag could only claim. Matching by tree, not by commit, lets a squash reuse its branch's run. A first-parent-only check was rejected: a merge commit could carry an untested second parent.

## Consequences
One suite run per merge. Code that lands on main between a gate and its merge means taking main in and gating again. The top-level `.work/` must stay out of every check, analysis and test (`scripts/wall-check.sh` leaves it out). Notes live in the clone's git folder, so a gate counts only in the clone that ran it.
