---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - DESIGN.md holds the friction's evidence from this repo's history (git log, records, CI runs), its root cause, 2-4 options with their cost and what each removes, and one recommendation
  - a Fable review of DESIGN.md's findings and recommendation is answered in it
  - the owner's call is on a dert sheet and recorded; follow-up work is backlog items or units
---

# task/suite-lead-time

## Purpose
Stack retrospective, friction 4: a whole suite run builds content, unpacks assets and compiles the Rust tests before the first test, about 2.5 minutes. Measure where the lead time goes, locally and on CI, and find what can be cached, skipped or overlapped without weakening what the suite proves.

## Scope
In: an investigation of the suite's preparation (scripts/test.sh, build.sh, vendor.sh, ui-analyze.sh, content.sh, fixtures.sh, mise-tasks/assets) and of ci.yml's linux job; DESIGN.md's breakdown, root causes, options and recommendation; the measurement for a quiet rob1.
Out: code changes (the follow-up units do them); the suite's budget and what it counts (D-SC4FSQVV67QKFLLA, D-4DCUEZRCVRYPM5K4); the windows job's cache (B-WXOJH5O4LP5HKW5M).

## Context & constraints
- Read-only investigation from existing data: no builds, no CI dispatches, no measurements on rob1, which is loaded by other projects. GitHub API calls were kept to a handful and none were polled.
- Must stay true: the suite builds and runs everything it proves; CI compiles mork's own code from clean on every run; the budget counts tests, not builds (D-SC4FSQVV67QKFLLA); third-party sources compile once and are cached (D-4DCUEZRCVRYPM5K4).

## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
DESIGN.md has the Fable review answered: H1-H4 accepted (O1 reshaped to dev-profile tools, with world-test built only when deploy asks; O2 tightened), M1/M3/M4/M5 accepted, M2 and M6 amended, all Low items accepted. Next, the lead puts the owner's two calls (when O1 and O2 run; whether the release world-test leaves the suite) on a dert sheet and records the answers. The rob1 measurement in DESIGN.md runs when rob1 is quiet enough for M4.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- The breakdown comes from the `--- <step>: N s` lines of 40 green CI linux logs (2026-12-07/08) and from rob1's suite logs. The aggregate is in the scratchpad file U-PMRFRQNH7P3UQYJN-ci-prepare.txt. The step times of CI runs 48184530705, 48185317826, 48186034952 and 48186670688 are in U-PMRFRQNH7P3UQYJN-run-*.json. CI's preparation has a median of about 280 s against 65 s of Rust tests; rob1's is about 120-190 s warm and about 525 s in a new worktree.
- R1 (two release cargo environments): in CI run `ci2-full`, the Pinned assets step spent 38 s compiling the binary the suite's unpack had built 8 minutes earlier. The unpack step has taken 7-12 s since 0c78bd7 gave mork-assets a dependency on mork-core; before, it took 1-2 s. core/build.rs reruns on MORK_BUILD_ID, which only build.sh sets. On every run, build linux recompiles all 65 crates of the release tree, while the windows cross build recompiles 3.
- R2: only bundle.sh and world.sh read world-test, and it costs the suite 12-17 s on CI and 14-28 s on rob1.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] backlog: O1, the tools (mork-assets in test.sh's unpack and in mise-tasks/assets) built in the dev profile, so build.sh is the only release caller, and world-test built by build.sh only when deploy asks (DESIGN.md)
- [ ] backlog: O2, pinned third-party outputs (deps, vendor objects for each variant, the analyzer binary) in an immutable store under MORK_BUILD, keyed by stamps that include the compiler, with an actions/cache of it on CI (DESIGN.md, H4)
- [ ] backlog: fixtures.sh#fetch races between worktrees (a fixed .partial name, rm -rf, mv onto an existing folder); use mktemp -d beside the target and mv -T
- [ ] backlog: nothing prunes MORK_BUILD (35 folders, 68 GB on rob1): remove store keys no pin names, and folders of checkouts that are gone
- [ ] decision: tools build in the dev profile; shipped binaries come from build.sh, the one release caller (with O1; refines D-SD7M4DRPYS7VCG7N and D-25NNWIRHCCKJBMSL)

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 designer: DESIGN.md filled in from CI logs, rob1 suite logs and the scripts: root causes R1-R4, options O1-O3 and the rejected options, the recommendation, and the measurement for a quiet rob1
- 2026-12-09 Fable review of 9c7035d answered in DESIGN.md's Review section: O1 builds the tools in dev and world-test only on request; O2 gets a content-keyed immutable store; R1's mechanism comes from the logs; the measurement plan times the prepare commands directly
