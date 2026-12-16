---
phase: execute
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
- 2026-12-16 initialized
- 2026-12-16 phase initialize → execute
