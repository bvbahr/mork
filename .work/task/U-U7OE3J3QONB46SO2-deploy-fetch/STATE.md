---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - deploy.sh keeps the fetch's status (the remote tar and the local extraction, under pipefail) instead of discarding it, and requires the provenance beside run/; a failed or partial fetch keeps what arrived and fails the deploy even when the run passed
  - a test in the repo's suite proves a cut or failed fetch fails the deploy and a whole one passes
  - CI green on the branch
---

# task/deploy-fetch

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-R4W7IBJCD3XA3DDJ Deploy fails when the logs come back incomplete

### Why
deploy.sh's header says logs that did not come back fail the deploy, but its fetch pipes the remote tar into a local tar with || true under sh, so both failures are discarded and only run/ and the stamp are checked: a cut stream can lose the shots, the provenance or later files of run/ while the deploy exits 0.

### Notes
- deploy.sh keeps the status of the fetch (the remote tar and the local extraction, under pipefail once the script is bash) instead of || true, and requires provenance beside run/. A failed or partial fetch keeps what arrived for diagnosis and fails the deploy when the run itself passed.
- From overarching review 20.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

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
