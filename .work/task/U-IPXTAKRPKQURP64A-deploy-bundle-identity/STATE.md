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
In: bundle.sh takes the identity of the build it is to bundle and refuses another; its two callers, deploy.sh and bundle-archive.sh, sample it once their build ends (env.sh's bundle_identity, the one statement of which files hold it); measure-test.sh's cases; D-PWALBU6IOERJVPIA's and env.sh's build_lock wording.
Out: holding build_lock across a caller's build and bundle (rejected, Notes); a real deploy to the reference machine, which the change's script test covers without.

## Context & constraints
A build clears its identity files as it starts and writes them last, so a build still running when a caller samples fails the sample; what remains open is a whole build of other code between the caller's build ending and its sample, two adjacent commands of the caller.

### Origin
Promoted from backlog: B-H7KKFYFX45U4RXGY A deploy's bundle is of the build that deploy made

### Why
deploy.sh builds, then bundles, in two calls that each take build_lock; bundle.sh takes no expected identity, and `harness stamp built` (identity.rs `built`) checks only that the build's identity files agree with each other. Every build between the two is refused, except a complete `build.sh linux --bundle` (deploy's own), so a second deploy of the same checkout that rebuilds moved code between the calls ships the second build: truthfully named, but not the build the first deploy made (overarching review 19).

### Notes
- Fix: bundle.sh takes the identity deploy sampled after its build and refuses another. Holding the lock across both calls is the weaker option, as build.sh and bundle.sh each take it.
- Reword with the fix: D-PWALBU6IOERJVPIA ("a build between deploy's build and its bundle is refused by `harness stamp built`") and scripts/env.sh's build_lock comment, which hold for every build but a complete `linux --bundle`.


## Next
Fixing the pi review's findings (review.md: 0 Must, 3 Should, 3 Nit) on task/deploy-bundle-identity: build.sh hands its caller the identity it recorded while it still holds build_lock, so nothing is sampled unlocked (S1, S2); the decision's and env.sh's wording made true (S3); the Nits. Then check, the suite and CI.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: scripts/bundle.sh takes `<identity>` and, under build_lock, refuses a build whose `bundle_identity` differs ("bundle: the build is <name>, not <name>, the build this bundle is of: another build ran since; build again"); scripts/deploy.sh and scripts/bundle-archive.sh pass `$(bundle_identity)` sampled right after `build.sh linux --bundle`.
- Criterion 2: scripts/measure-test.sh `bundled` runs the real bundle.sh on a test folder whose identities name `moved`: given that identity (the unchanged case) it passes the identity check and is refused only by `stamp unmoved`; given the checkout's (a build of other code since) it is refused with the new message; neither leaves a bundle folder. The deploy stand-in's bundle refuses any identity but the one the stand-in build recorded, so every `deployed_with` case shows deploy passing its sample. `mise x -- scripts/measure-test.sh` exit 0. Negative controls, run again after main's merge: with bundle.sh's comparison disabled the between case fails ("a bundle of a build that ran after the caller's was made, or refused for another reason"); with deploy passing a mangled identity every deploy case fails (exit 1, "a deploy whose logs came back whole exited 1, not 0"); restored, exit 0.
- Criterion 3: D-PWALBU6IOERJVPIA's Decision and Why, and env.sh's build_lock comment, reworded. After main's merge: `mise run check` exit 0 (28 s of 60 s); `mise run test` exit 0 (76 s of 120 s, unmeasured; measurement glue passed). CI run 48613510719 on fe92167d: linux and windows success.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: a bundle is of its caller's build by the identity sampled after it, not by holding build_lock across both calls; carried by D-PWALBU6IOERJVPIA's rewording, so no new record
- [ ] perf: no performance surface beyond one `harness stamp built` call per deploy and bundle (a warm harness, a fraction of a second); nothing deferred

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 bundle.sh takes its caller's sampled identity; deploy.sh and bundle-archive.sh pass it; measure-test.sh covers both cases
- 2026-12-10 resumed after review 32's pause: main merged, suite and negative controls run again
