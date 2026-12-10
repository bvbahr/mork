---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - bundle.sh refuses to bundle a build whose identity differs from the one deploy.sh passes it, and deploy.sh passes the identity it sampled after its own build
  - a script test shows a build between deploy's build and its bundle refused, and the unchanged case accepted
  - D-PWALBU6IOERJVPIA and scripts/env.sh's build_lock comment state what now holds; check, the suite and CI green
---

# task/deploy-bundle-identity

## Purpose
A deploy ships the bundle of the build it made: bundle.sh takes the identity deploy sampled after its build and refuses any other.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-H7KKFYFX45U4RXGY A deploy's bundle is of the build that deploy made

### Why
deploy.sh builds, then bundles, in two calls that each take build_lock; bundle.sh takes no expected identity, and `harness stamp built` (identity.rs `built`) checks only that the build's identity files agree with each other. Every build between the two is refused, except a complete `build.sh linux --bundle` (deploy's own), so a second deploy of the same checkout that rebuilds moved code between the calls ships the second build: truthfully named, but not the build the first deploy made (overarching review 19).

### Notes
- Fix: bundle.sh takes the identity deploy sampled after its build and refuses another. Holding the lock across both calls is the weaker option, as build.sh and bundle.sh each take it.
- Reword with the fix: D-PWALBU6IOERJVPIA ("a build between deploy's build and its bundle is refused by `harness stamp built`") and scripts/env.sh's build_lock comment, which hold for every build but a complete `linux --bundle`.


## Next
Paused for fix/review-32's crash fix. Branch task/deploy-bundle-identity (origin, b61e4223) holds the code commit 'bundle.sh refuses a build other than its caller's'; the suite, CI and evidence remain. Resume from that branch when a coder slot frees.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
