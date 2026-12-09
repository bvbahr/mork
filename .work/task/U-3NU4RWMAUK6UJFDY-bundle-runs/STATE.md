---
phase: finalize
parent: U-X5SCOV2KF2G6VDXU
owner:
  - agent (drive coder)
created: 2026-12-09
success_criteria:
  - bundle.sh ships client-other-digest, and `mise run deploy bundle-runs client-test` passes on the reference machine
  - bundle.sh ships scripts/ and the linux build's files by rule, with no per-run list; build.sh leaves no file of an earlier build in the variant's folder
  - CI green at the tip; the suite gains no step
---

# task/bundle-runs

## Purpose
A bundle offers only runs it can make: each run bundle-run.sh offers finds on the target what its
script finds in a built checkout, because the bundle ships what a built checkout holds, by rule.

## Scope
In: bundle.sh (every script, every file the linux build made, their checksums), build.sh (a variant
folder holds only this build's files; every program in it held to the glibc floor).
Out: bundle-run.sh and budget.sh (task/deploy-lock); the unpacked assets (B-5S4AF5EBEST2BS4L).

## Context & constraints
The bundle is laid out like a built checkout (D-ZPKOLVF6FK4D3ZIK), so a run finds there what its
script finds in a checkout, where the suite runs it, as long as the bundle ships what the checkout
holds rather than a hand-picked subset. A file of an earlier build must not ship under this build's
identity (D-APOFYGVUKEGASUON).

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
- criterion 1: mise run deploy bundle-runs client-test at 2678adb5 passed on the reference machine, exit 0; all eight scenarios ok, first 'ok: another digest stops the client first'; bundle 214M, 102 s start to logs back with a cold cargo release build after the merge of main (logs build/15a0f2ac7d50/deploy/bundle-runs-2678adb5db/client-test)
- criterion 2: bundle.sh copies scripts/*.sh and every file at the top of the linux variant's folder (find -maxdepth 1 -type f), no per-run list; the shipped provenance at 2678adb5 checksums client, client-other-digest, client-window, ui-test, unit-test, window-close, world-test, the identities, the font licence and mork-server; build.sh removes its variant folder's top-level files after mkdir, and its glibc floor check now covers every program there (the deploy's build passed it with client-other-digest, ui-test, unit-test and window-close)
- criterion 3: CI run 48245155037 at the tip 8222cfbb green (linux 7m44s, windows 2m48s); scripts/test.sh has no step beyond main's

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: a bundle ships what a built checkout holds, by rule (every script under scripts/, every file the linux build made), never a list kept per run; a run bundle-run.sh offers finds what its script finds in a checkout, where the suite runs it, and its proof on the target is its deploy. Rejected: a check reading each run's needs from script text, and a table of needs per run, a second statement of what the scripts say (refs scripts/bundle.sh, scripts/bundle-run.sh, scripts/build.sh; related D-ZPKOLVF6FK4D3ZIK)
- [x] learning: what a shell script needs cannot be read reliably from its text: a check that followed our conventions (sourced scripts, env.sh's *_binary helpers, content_dir <literal>) missed sets passed as arguments (frames_run crowd trial-actors), the unpacked assets and measure.env while its own test passed. Prove a run by running it.
- [x] perf: no runtime surface. The bundle gains client-other-digest, ui-test, unit-test and window-close: 214M against 174M; deploy client-test 102 s start to logs back at 2678adb5, but with a cold cargo release build after the merge of main (about 70 s of it), so not comparable with the warm 22 s at 4ee4dbe5. The suite gains no step. No gap.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 bundle.sh ships client-other-digest and refuses a bundle bundle-check.sh fails; bundle-test.sh in the suite
- 2026-12-09 review: bundle-check.sh and its suite step dropped; bundle.sh ships every script and every file of the linux build by rule; build.sh clears its variant folder's files and floor-checks every program in it
- 2026-12-09 harvested: decision D-PWALBU6IOERJVPIA, learning L-WUH27DMKJD4YXURQ; perf: the bundle 214M against 174M; the suite gains no step
- 2026-12-09 phase execute → finalize
