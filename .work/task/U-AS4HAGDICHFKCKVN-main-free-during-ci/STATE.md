---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - once a merge is pushed, records and the next squash go on main without waiting for its CI, and the merge's log record is on origin's main within a minute or two
  - a second code merge may be pushed while the first one's CI still runs. Each merge has its own run, and one that ends red is told at the next merge and at the start of a pass, and is logged
  - what guards the push holds as before (clean, at the merge's commit, the gate accounted for, the count of merges since the last review)
  - '`scripts/integrate-test.sh` covers a second merge during the first one''s CI, a red run told later, and a commit on main by the other leads in between'
---

# task/main-free-during-ci

## Purpose
While CI runs on a merge, 14 to 23 minutes, `integrate` holds the main checkout: a commit there meanwhile, records too, stops it. So neither lead can write a record or prepare the next merge. About 8 of 51 hours went by so (measured 2026-12-26), and the owner agreed the same day to have it changed. It unblocks milestone/horde, whose merges wait on each other.

## Scope
In: the wait and the log record in `integrate`; what counts as the same code for a reused gate; a counted run on the measuring host in place of the local `mise run test`.
Also in, from B-Y6HVTY7KHMN6UZE2, dropped into this unit: a project log without its last newline is refused before the push; AGENTS.md says who writes a review's record; `integrate` pushes to `github` itself (that item said one push to origin reaches both, but in this clone origin is gitea alone).
Out: how long CI takes; pruning a branch whose records differ from main's. It stays kept and reported, as before: whether main holds all of a branch's records was got wrong twice (a renamed file), and a wrong answer deletes them.

## Context & constraints
- The log record goes on top of whatever main holds by then.
- Records of either lead undo a branch's gate today, since whole trees are compared. Five counted runs on the measuring host took 356 to 424 s with their builds, `mise run test` in a gate here 6 to 20 min.
- The judgements stay in the harness and the steps in the script (D-SW75FPCZYXXXX77O). D-DOPSLJLRFM5PMA55 says what a gate is and is amended with this change.
- Support work: it takes the lead's one compiling place only between two steps of the horde.

## Next
The owner asked on 2026-12-27 why all sessions must use the main checkout. They need not, so DESIGN.md here is likely to be replaced: a design in which each session merges from its branch's own worktree and pushes straight to origin's main, without the lock and without the log's second commit, is with the reviewer (the owner's wish). It is briefs/land-from-any-worktree.md on the shelf, its review land-from-any-worktree-review.md beside it. When the review is in, the owner hears what came of it and says whether it is built; it would supersede D-KA5BQEXW4ECSEZCJ, which is their ruling. Until then main's lock is let go right after a merge's push and size line, and the merge is logged as unfinished (first done with 20fad1144).

## Evidence

## Harvest
