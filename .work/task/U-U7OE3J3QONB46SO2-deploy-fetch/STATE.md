---
phase: finalize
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
deploy.sh's exit status is what a deploy is judged by; a fetch of the logs that failed or was cut short must fail it, as its header says, rather than exit 0 on whatever part of run/ arrived.

## Scope
In: deploy.sh's fetch of the logs and its header; a test of deploy.sh against a stand-in target in measure-test.sh.
Out: the run, the shipping of the bundle and the cleanup on the target, which are unchanged.

## Context & constraints
The exit status stays the run's, except for logs that did not come back whole or hold no complete stamp (deploy.sh's header). Tested with a stand-in target only: the reference machine is the lead's while this runs.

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
CI on the branch: the push to the gh remote was refused here (ssh publickey denied), so the lead pushes task/deploy-fetch and runs ci.yml; then the lead's review.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- deploy keeps the fetch's status and requires the provenance (commit aa1900d3, scripts/deploy.sh): `remote … | tar -xzf - -C "$logs" || fetched=$?` under pipefail; a nonzero fetch, or no run/ or provenance, says "the logs did not come back whole … what came is in <logs>" and fails a run that passed; the header says so.
- the test (scripts/measure-test.sh, `deployed_with`): deploy.sh from a stand-in checkout against a stand-in ssh target; whole fetch exit 0 with status, console.log, run/, shots/ and provenance; cut (stream ended short, ssh 0) exit 1 keeping run/; lost (whole stream, ssh 255) exit 1 keeping run/ and provenance; a run of status 5, cut or whole, exits 5; the target's folder gone each time. Against main's deploy.sh the same test fails: cut and lost exit 0, not 1.
- `mise exec -- scripts/measure-test.sh`: exit 0, three runs in a row; `mise run test` (unmeasured): exit 0, "measurement glue: 6 s", "the suite took 109 s of its 120 s budget", time not judged.
- CI: not run yet (Next).
- CI green on the branch at 37eb994f: run 48470122288 (https://github.com/bvbahr/mork/actions/runs/48470122288). pi's review (gpt-6-astra medium): no blocking findings; its one nit, a stale commit hash in this Evidence, is fixed.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- perf: no runtime surface: the change is the status of one pipeline after the run, on the build host, and a test step of a few seconds in measure-test.sh (five stand-in deploys, each 0 to 1 s by its own report; the whole measurement glue step took 6 s in an unmeasured suite); nothing measured, no gap left.

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 deploy.sh keeps the fetch's status and requires the provenance; measure-test.sh runs deploy.sh against a stand-in target (whole, cut, lost)
- 2026-12-10 suite passes; push to gh refused (publickey), CI left to the lead
- 2026-12-10 phase execute → finalize
