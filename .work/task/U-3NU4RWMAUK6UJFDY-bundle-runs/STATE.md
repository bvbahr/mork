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
Ready for the lead's review and merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- criterion 1: mise run deploy bundle-runs client-test at 4ee4dbe5 passed on the reference machine, exit 0, 22 s; every scenario ok, first 'ok: another digest stops the client first' (logs build/15a0f2ac7d50/deploy/bundle-runs-4ee4dbe5af/client-test); the bundle passed bundle-check.sh inside bundle.sh
- criterion 2: bundle-check.sh on a bundle laid out as bundle.sh made it before this unit refuses it with 'run client-test needs out/linux/client-other-digest, which the bundle leaves out'; bundle.sh runs it before it writes provenance, so a failure removes the bundle and deploy stops on the build host
- criterion 3: scripts/bundle-test.sh (suite step 'bundle check', ~2 s) passes a complete bundle without window-close and fails a broken one naming client-test/client-other-digest (*_binary), bench/mork-server (through server_start), world/world-test (variant_dir), frame/frames.sh (script), ui-screen/skewed (content set) and shot (no script); passed locally
- CI run 48241680377 at 4ee4dbe5 green (linux check and test with the bundle check step, windows)

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: a bundle offers only runs it can make; bundle.sh refuses one that bundle-check.sh finds lacking, what a run needs read from the bundle's own scripts (refs scripts/bundle-check.sh, scripts/bundle.sh)
- [ ] learning: bundle-check.sh sees only what a run reaches by convention: scripts named literally after $(dirname "$0")/ or $here/scripts/, binaries through env.sh's *_binary/*_identity helpers or $(variant_dir linux)/<file>, sets by content_dir <literal>; a path built any other way escapes it
- [ ] learning: perf: deploy client-test from a warm build took 22 s start to logs back with a 174M bundle; bundle-check.sh takes ~0.8 s on rob1, the suite's bundle check step ~2 s

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 bundle.sh ships client-other-digest and refuses a bundle bundle-check.sh fails; bundle-test.sh in the suite
