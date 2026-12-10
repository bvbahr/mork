---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - bundle.sh refuses to bundle a build whose identity differs from the one deploy.sh passes it, and deploy.sh passes the identity its own build handed it while holding build_lock
  - a script test shows a build of other code between deploy's build and its bundle refused, and a build of the same code there accepted
  - D-PWALBU6IOERJVPIA and scripts/env.sh's build_lock comment state what now holds; check, the suite and CI green
---

# task/deploy-bundle-identity

## Purpose
A deploy ships the bundle of the build it made: bundle.sh takes the identity deploy's build handed over and refuses a build of other code.

## Scope
In: bundle.sh takes the identity of the build it is to bundle and refuses another; build.sh's `--bundle <identity file>` hands its caller the identity it recorded while it still holds build_lock; its two callers, deploy.sh and bundle-archive.sh, pass that to bundle.sh; measure-test.sh's cases; D-PWALBU6IOERJVPIA's and env.sh's build_lock wording.
Out: holding build_lock across a caller's build and bundle (rejected, Notes); a real deploy to the reference machine, which the change's script test covers without.

## Context & constraints
Nothing is sampled unlocked: the identity is handed over under the lock, so a later build cannot clear or replace it before the caller reads it (review S1, S2). bundle.sh waits for a later build and then compares by code, so a same-code rebuild in between is accepted, as on main.

### Origin
Promoted from backlog: B-H7KKFYFX45U4RXGY A deploy's bundle is of the build that deploy made

### Why
deploy.sh builds, then bundles, in two calls that each take build_lock; bundle.sh takes no expected identity, and `harness stamp built` (identity.rs `built`) checks only that the build's identity files agree with each other. Every build between the two is refused, except a complete `build.sh linux --bundle` (deploy's own), so a second deploy of the same checkout that rebuilds moved code between the calls ships the second build: truthfully named, but not the build the first deploy made (overarching review 19).

### Notes
- Fix: bundle.sh takes the identity deploy's build handed over and refuses another. Holding the lock across both calls is the weaker option, as build.sh and bundle.sh each take it; the caller sampling the identity files after its build (the first cut) left a window unlocked (review S1, S2).
- Reword with the fix: D-PWALBU6IOERJVPIA ("a build between deploy's build and its bundle is refused by `harness stamp built`") and scripts/env.sh's build_lock comment, which hold for every build but a complete `linux --bundle`.


## Next
The review's findings (review.md) are fixed on task/deploy-bundle-identity and CI is green: hand back for merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: scripts/bundle.sh takes `<identity>` and, under build_lock, refuses a build whose recorded identity differs ("bundle: the build is <name>, not <name>, the build this bundle is of: another build ran since; build again"). scripts/build.sh `--bundle <identity file>` writes the identity it recorded there before it exits, so while it still holds build_lock; scripts/deploy.sh and scripts/bundle-archive.sh pass it a file of their own (removed however they end) and give bundle.sh what it holds. A real `mise run bundle` (bundle-archive.sh, local only) built, handed over and archived: exit 0, mork-bundle-05e4a94e86-14bd4983.tar.gz (58M).
- Criterion 2: scripts/measure-test.sh `bundled` holds the test folder's build_lock in place of a later build, starts the real bundle.sh with the caller's identity (`moved`), writes the later build's identity files and lets go: bundle.sh says it waits, then a build of the same code is taken as the caller's (refused only by `stamp unmoved`, the checkout having moved) and a build of other code is refused with the new message; neither leaves a bundle folder. The stand-in checkout's build hands over `deploy-test` while its identity files name a later build of other code, and its bundle takes only `deploy-test`, so every `deployed_with` case and a new bundle-archive.sh case show the callers passing the handed identity, never a sample of the folder (the old race). `mise x -- scripts/measure-test.sh` exit 0 (6 s). Negative controls, each exit 1, restored exit 0: callers sampling the identity files as before fail every deploy case and the bundle-archive case ("bundle: given <name later>, not the identity the build handed over"); bundle.sh without build_lock fails both `bundled` cases; bundle.sh's comparison disabled fails the other-code case.
- Criterion 3: D-PWALBU6IOERJVPIA's Decision and Why, and env.sh's build_lock comment, say the lock is not held between the two calls, the build hands the identity over under it, and bundle.sh waits for a later build and refuses it if of other code; the decision's refs carry deploy.sh and bundle-archive.sh, and env.sh's bundle_identity is gone (bundle.sh its one reader). `mise run check` exit 0 (26 s of 60 s); `mise run test` exit 0 (75 s of 120 s, unmeasured); `dev-proc check` ok. CI run 48621834948 on 113a6b9e: linux and windows success.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: a bundle is of its caller's build by the identity the build hands over under build_lock, not by holding the lock across both calls nor by sampling after the build; carried by D-PWALBU6IOERJVPIA's rewording, so no new record
- [x] perf: no performance surface: one small file written by the build and read by its caller; bundle.sh's identity check is the `harness stamp built` call it already made; nothing deferred

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 bundle.sh takes its caller's sampled identity; deploy.sh and bundle-archive.sh pass it; measure-test.sh covers both cases
- 2026-12-10 resumed after review 32's pause: main merged, suite and negative controls run again
- 2026-12-10 review (review.md) fixed: build.sh hands its caller the identity under build_lock (S1, S2), wording made true (S3), refs, bundle-archive.sh case and wrapping (N1-N3); criteria 1 and 2 reworded to the handover
- 2026-12-10 merged aa93d2ca (check + suite green on the merge); pi verify: all six fixed, four nits left as they are
- 2026-12-10 phase execute → finalize
