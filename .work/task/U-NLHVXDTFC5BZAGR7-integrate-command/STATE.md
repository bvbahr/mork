---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-16
success_criteria:
  - mise run integrate <unit> <branch> [--review-fix] does steps 1-6 of the reviewed proposal in Scope, and AGENTS.md's integrate key names it
  - It refuses a dirty checkout, an empty diff, ambiguous merge-count history and a moved branch tip, with a test of each
  - One real code merge and one records merge are integrated with it, their log lines correct
---

# task/integrate-command

## Purpose
The lead's integration obligations after a merge commit run as one command, so none depends on the lead's memory (owner, 2026-12-16: mechanize the drift; two code merges skipped mise run sizes, and merge log lines carried the branch's CI id where review 58 wants main's).

## Scope
In: `mise run integrate <unit> <branch> [--review-fix]`, a lead-only task in `mise-tasks/integrate` calling
`scripts/integrate.sh`, named in AGENTS.md's `integrate` key. astra reviewed the proposal and corrected it to these
steps.

Before invoking it, the lead:
- addresses the review;
- verifies the dispatched `ci.yml` run for the exact branch tip (linux, windows and windows-run green) and reads its
  test-time comparison;
- tests the merged result as the unit's plan requires;
- commits it on main with the `Work:` trailers.

A `.work/`-only merge needs no CI run. The command then:
1. **Check.** It requires a clean main checkout, working tree included, and identifies the integration commit and the
   reviewed branch tip.
   - It classifies the merge from its diff against its first parent: only `.work/` changes is records; anything else
     is code.
   - It refuses an empty diff.
2. **Push.** It pushes main at that exact commit before any further commit.
   - For code, it runs `mise run sizes` there.
   - For code, it takes the `ci.yml` run ID of the main push for that exact SHA, not the branch dispatch's. It polls no
     more often than every 120 s.
   - It stops on failure or missing evidence, and resumes at the same commit without repeating completed records.
3. **Prune branches.** It prunes only branches proved merged into main.
   - It removes their clean, unlocked agent worktrees before deleting the branches. It never removes the demo worktree
     and never force-removes a worktree.
   - It refuses deletion if a local or remote tip has moved, and guards remote deletion with an expected-SHA lease.
   - A squash is not ancestry proof: a branch is kept unless its exact reviewed tip is independently proved
     integrated.
   - It reports anything it keeps.
4. **Prune builds.** It runs `mise run prune-builds --remove` unattended and reports the unknown folders with their sizes.
5. **Log.** It appends exactly one project-unit log line with `dev-proc note`, then commits and pushes it:
   - code: `drive: <unit> merged <commit>, CI <main run id>; merge n of 3 since the review at <review commit>`;
   - `--review-fix`: `drive: <unit> merged <commit>, CI <main run id> (review-fix, not counted)`;
   - records: `drive: <unit> merged <commit> (records)`.

   The count comes from the latest explicit review reset and the counted lines after it. It refuses ambiguous or
   incomplete history rather than guess. Neither exception resets the count or narrows the next review's range.
6. **Review due.** At three, it requires the lead to perform and record the overarching review before another counted
   merge.

Out (the lead's):
- unit evidence, harvest and closure;
- stopping leftover processes;
- `mise run sizes results <archive>` for a returned trial archive;
- the tracer follow-ups: demo and manual, the milestone note and the direction review.

The proposal and astra's review are in the lead's session; this Scope is the reviewed text.

## Context & constraints
The owner asked for this on 2026-12-16, so it is pulled under the pull rule despite game-facing first. It runs when a
drive slot is free, after the game-facing units ahead of it.


## Next
Finalize: harvest, then close.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- scripts/integrate.sh and mise-tasks/integrate built to Scope steps 1-6; scripts/integrate-test.sh (in mise run test, step integrate) holds the refusals (dirty checkout, empty diff, ambiguous history, no reset line, fourth counted merge, moved tip locally/remotely/between runs, red CI), the three log lines, the 120 s poll, resume without a second record, and the keeps (unproved squash, locked, unclean, demo). A trial run in a clone against the real project log counted 'merge 2 of 3 since the review at 969c9675' (one counted merge since review 58).
- CI run 49828757334 on the tip before this line: linux, windows, windows-run green on the rerun of linux (first attempt: the drawn steps 109 s of 105, as main's own recent runs 106 and 108; the integrate step takes 2 s); local suite 98 s of 151 (unmeasured).
- review round 1 fixed (6 musts, 2 shoulds): tree proof by merge-tree, agent-worktree-only removal with tips revalidated, porcelain -z read once, no state before validation and a full-SHA checkpoint, whole log records (scripts/integrate-log.sh, tested by integrate-log-test.sh), resumable log commit and push, fail-closed checkout and remote, recovery tests; local suite 100 s of 151 (unmeasured).
- review round 2 fixed (6 items): exact one-insertion diff for a pending or completed log commit, whole record forms and a start-anchored reset, direct agent-* worktrees kept as NUL-safe arrays, origin revalidated before pruning and logging, --no-renames -z classification; each with a fixture in integrate-test.sh / integrate-log-test.sh; suite 112 s of 151 (unmeasured).
- round 3: pending recovery needs a successful extraction, a nonempty checkpoint line and no mode change; the reset is one anchored form (review n: or review n (from..to): ...; the count restarts here, merge 0 of 3 since the review at to); the exact insertion must lie in ## Log, pending and completed; tests for each
- round 4: a failed git diff --summary refuses the pending change (stubbed git, pending-summary); the prose-only log fixture is restored
- criterion 3: the code merge 222b6112 integrated by the command itself (main CI 49859778122 green, sizes 67.2/274.7 MB, branch and build folder pruned, log 'merge 1 of 3 since the review at 93f38b9a', a507ad09); the records merge a9a45785 (review 59 fixes) integrated as '(records)' with no CI or sizes (5c65b6b0). It kept task/review59-fixes because the conflict-resolved squash's tree differs from the branch merge, as designed; the branch was removed by hand after its files were checked equal on main

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] decision: integrate prunes a branch only when its merge is proved by tree, so a conflict-resolved squash keeps the branch for the lead to remove → D-2WDMCXIM4XU4YTE6
- [x] backlog: integrate leaves the harness's worktree-agent-<id> branch of a pruned agent worktree → B-O3COAKVNM4HHQ4AX

## Log
- 2026-12-16 initialized
- 2026-12-16 phase initialize → execute
- 2026-12-16 phase execute → finalize
