---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-17
success_criteria:
  - AGENTS.md says a unit runs its affected tests while iterating and one passing full suite on the candidate it sends to review, again only when later changes, unclear coverage or its plan call for it; CI, measured runs, the merge gate and the records-only exception unchanged
  - integrate accepts a merge without a local full suite only when a green CI run of the branch tested a commit whose tree equals the squash's tree, verified before the push; otherwise it requires the local gate as today; main's CI after the push unchanged
  - 'integrate-test covers: an equal tree reused, a differing tree refused, a red or missing branch run refused'
---

# task/merge-gate-reuse

## Purpose
The owner chose (drive-calls/2026-12-17-suite-cost): a unit iterates on its affected tests and runs the full suite once on its review candidate; and a merge skips the lead's local full suite when a green CI run on the branch tested exactly the tree the squash produces. Both cut repeated full-suite runs without merging anything untested.

## Scope
In: AGENTS.md's test cadence and integrate rules; scripts/integrate.sh and the harness's integrate module (`reuse`, the log's gate clause); scripts/integrate-test.sh.
Out: the dev-drive skill's wording of the merged-result rule (outside the repo); main's CI after the push.

## Context & constraints
The local gate is run by the lead before integrate, so integrate cannot see it; the reuse is checked from CI's runs and git trees, not binaries.

## Next
Review, then the lead merges.

## Evidence
- criterion 1: AGENTS.md `test cadence` paragraph (why only); CI, measured runs, merge gate, records-only exception untouched.
- criterion 2: `harness integrate reuse` takes the first green, completed run of the branch (dispatched ci.yml, newest first) whose tested commit's `^{tree}` equals the squash commit's, before the checkpoint and push; `--reuse-ci` refuses otherwise, naming the local gate. Harness test `a_branch_run_gates_a_merge_only_on_the_same_tree`, `a_gate_clause_after_the_ci_leaves_the_record_whole`.
- criterion 3: integrate-test cases reuse (equal tree, log line and output name run and tree, main's CI still polled), reuse-again (reuse survives a run again), other-tree (squash-extra), reuse-none/red/unfinished/unknown, neither, both; records merge owes no flag.
- gate on the candidate: check 8 s, analysis 7 s, suite 119 s of its 151 s budget (unmeasured, build host), integrate-test ok.
- merged d2849bbf, CI 50128608771 green; integrate ran with --local-gate; integrate-test covers neither/both refused, reuse-ci tree match, and the merge-commit intruder

## Harvest
- [x] decision: a code merge states its tests with `--local-gate` (the lead's word, as integrate cannot see the lead's run) or `--reuse-ci` (integrate checks a green branch run of the same tree); neither or both is refused before anything is written; a run again needs neither, the first run's gate stands
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-17 initialized
- 2026-12-17 phase initialize → execute
- 2026-12-17 AGENTS.md test cadence; integrate --local-gate | --reuse-ci with tree-equal branch-run reuse, logged in the drive line; integrate-test cases; gate green (check 8 s, analysis 7 s, suite 119 s)
- 2026-12-17 review fix round: the log commit is checked, by id, as the gated merge's child inserting the saved record alone before it is pushed; the branch-run search says when it was bounded (100); a running run with a success conclusion is refused; gate green (check 6 s, analysis 7 s, suite 117 s)
- 2026-12-17 phase execute → finalize
- 2026-12-17 merged d2849bbf (CI 50128608771); D-DOPSLJLRFM5PMA55 recorded
