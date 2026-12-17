---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-17
success_criteria:
  - 'A run that finds origin''s main advanced from its integration commit (or its log commit) by commits that change only .work/ resumes: it waits for the integration commit''s CI, prunes, and commits its log record on origin''s main, pushing only that record'
  - A run that finds origin's main advanced by anything else (a code commit, a merge commit, a rewrite) still refuses, naming it, with nothing written
  - integrate-test covers both, sharing existing fixtures; the integrate step's time before and after (three runs each) is reported, the suite being at 150 of 151 s
---

# task/integrate-shared-main

## Purpose
Two sessions push main (the drive and the owner's agent2 session); integrate must finish its merge when the other pushed records on top meanwhile, so a merge is never left unlogged and unpruned.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-EXWTFXQ35LJRDH44 integrate cannot finish when another session pushes records on top

### Why
TODO: the need or problem, and who has it.

### Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

### Notes
2026-12-17: the owner's agent2 session pushed f50925b7 (records) onto main right after integrate pushed 54333a4c. integrate stopped at assert_origin before CI, prune and log, and a run again refuses ("origin's main … is not 54333a4c, nor behind it, nor its log commit"). Finished by hand with the harness's log-line. With two sessions pushing main, integrate should accept origin's main advanced from the integration commit by commits of records alone, log on top of it, and never push them as its own.


## Next
Held on the owner: integrate-shared-main sheet (drive-calls/integrate-shared-main), after review rounds left 1 high and 2 medium; branch at 9159e6c1, CI green.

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
- 2026-12-17 initialized
- 2026-12-17 phase initialize → execute
- 2026-12-17 owner (sheet integrate-shared-main): agent2 works on branches and agent1 controls all merging; scrapped, D-KA5BQEXW4ECSEZCJ. Branch worktree-agent-a635b7eb655ea6e48 (9159e6c1) stays on origin, unmerged.
- 2026-12-17 phase execute → finalize
