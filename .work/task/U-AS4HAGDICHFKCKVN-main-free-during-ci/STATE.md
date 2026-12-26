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
Out: how long CI takes; pruning a branch whose records differ from main's. It stays kept and reported, as before: whether main holds all of a branch's records was got wrong twice (a renamed file), and a wrong answer deletes them.

## Context & constraints
- The log record goes on top of whatever main holds by then.
- Records of either lead undo a branch's gate today, since whole trees are compared. Five counted runs on the measuring host took 356 to 424 s with their builds, `mise run test` in a gate here 6 to 20 min.
- The judgements stay in the harness and the steps in the script (D-SW75FPCZYXXXX77O). D-DOPSLJLRFM5PMA55 says what a gate is and is amended with this change.
- Support work: it takes the lead's one compiling place only between two steps of the horde.

## Next
Designed anew and simpler, then reviewed once, since the owner chose the wider goal on 2026-12-26 (shelf sheet drive-calls/2026-12-26-open-questions, main-during-ci = original-goal): "look; this is pre-pre-alpha level project. Things are allowed to break - it's even expected". The lead reads that as leave for main to be red for a while, so nothing waits for a run to end, and most of what the first attempt had to guard falls away: it kept the checkout free while it went on holding the merge open.

The way to try first: push the merge, find its run, write the log record with that run's number at once and push it. The outcome is asked for later, by the next `integrate` and by `integrate cadence`, which name a run that ended red until a record answers it. The branch goes as soon as its tip is proved to be in main, whatever CI says later.

The first attempt (e2e10e12f) was never compiled or pushed and is with the account that wrote it. Its reviews, main-free-*.md among the shelf's briefs, say what such a change gets wrong: a merge counted twice, a test that does not break off the run it means to.

## Evidence

## Harvest
