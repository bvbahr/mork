---
phase: execute
parent: U-X5SCOV2KF2G6VDXU
owner:
  - agent (drive coder)
created: 2026-12-09
success_criteria:
  - bundle.sh ships client-other-digest, and `mise run deploy bundle-runs client-test` passes on the reference machine
  - bundle.sh refuses a bundle that leaves out a script, binary or content set any run bundle-run.sh offers needs, naming the run and the file, before anything is shipped
  - 'a script test in the suite proves that check: it passes a complete bundle and fails each kind of missing need (a binary, a script, a content set, a run with no script), and does not ask for a binary only an unoffered run uses'
---

# task/bundle-runs

## Purpose
A bundle offers only runs it can make: each run bundle-run.sh offers finds on the target every
script, binary and content set it needs, and a bundle that would break that is refused on the
build host, not found out by a 127 on the target.

## Scope
In: bundle.sh (ship client-other-digest; check the bundle before handing it over), a check script
that reads what each offered run needs from the bundle's own scripts, its script test in the suite.
Out: bundle-run.sh's lock block and header and budget.sh (task/deploy-lock); the unpacked assets
(B-5S4AF5EBEST2BS4L).

## Context & constraints
The bundle is laid out like a built checkout, so the run scripts reach binaries only through env.sh's
helpers (`*_binary`, `*_identity`, `$(variant_dir linux)/…`) and content through `content_dir`;
what a run needs can be read from its script and what that reaches. D-APOFYGVUKEGASUON: the bundle
is refused, not shipped, when it is not what it claims.

### Origin
Promoted from backlog: B-CO3G5EVODVMMYTOJ A bundle's client-test run ships the client-other-digest it runs

### Why
bundle-run.sh offers the `client-test` run, but bundle.sh does not ship `client-other-digest`, which client-test.sh runs, so the run fails on the target with status 127 (deploy build-provenance client-test at 1cc2880e). A bundle offers only runs it can make: ship the binary or drop the run from the bundle's list.

### Notes
The client-test run is kept and its binary shipped: it is the only check of the headless client
against a server on the reference machine.


## Next
CI on task/bundle-runs; then mise run deploy bundle-runs client-test.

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
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 bundle.sh ships client-other-digest and refuses a bundle bundle-check.sh fails; bundle-test.sh in the suite
