---
phase: execute
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - after the push, records and the next squash can be committed on main while CI runs, and `integrate` still ends with the merge's log record on origin's main
  - a second code merge is not pushed before the first one's CI has ended green, and a red run is still told and logged as today
  - the checks that guard the push (clean, at the merge's commit, the gate accounted for, the count of merges since the last review) hold as before
  - '`scripts/integrate-test.sh` covers a commit made on main during the wait, by this lead and by another'
---

# task/main-free-during-ci

## Purpose
While CI runs on a merge, 14 to 23 minutes, `integrate` holds the main checkout: a commit there meanwhile, records too, stops it. So neither lead can write a record or prepare the next merge. About 8 of 51 hours went by so (measured 2026-12-26), and the owner agreed the same day to have it changed. It unblocks milestone/horde, whose merges wait on each other.

## Scope
In: the wait and the log record in `integrate`; what counts as the same code for a reused gate; a counted run on the measuring host in place of the local `mise run test`.
Out: how long CI takes; two code merges under way at once; pruning a branch whose records differ from main's. It stays kept and reported, as before: whether main holds all of a branch's records was got wrong twice (a renamed file), and a wrong answer deletes them.

## Context & constraints
- The log record goes on top of whatever main holds by then, and only records may be pushed with it.
- Records of either lead undo a branch's gate today, since whole trees are compared. Five counted runs on the measuring host took 356 to 424 s with their builds, `mise run test` in a gate here 6 to 20 min.
- The judgements stay in the harness and the steps in the script (D-SW75FPCZYXXXX77O). D-DOPSLJLRFM5PMA55 says what a gate is and is amended with this change.
- Support work: it takes the lead's one compiling place only between two steps of the horde.

## Next
Reviewed with one round of fixes (bef43ccff), and the verification still found five faults. So it was made narrower: pruning goes back to what it was, and the lead names the merge (`--merge <commit>`) where records lie above it. The review of that found four more, three of them from asking the checkpoint whether a run is open, which git says already; those rules are being taken out, uncompiled. Then one verification and no further round: a fault of medium or higher after it stops the task for re-scoping. Then its tests when the compiling place is free, and the merge.

The first criterion is met in part only: records can be committed during the wait, the next squash cannot. The log record goes on top of main and is pushed there, so a squash below it would be pushed without its turn. It is prepared on a branch and committed once `integrate` has ended. The owner is asked whether that will do; until then the criterion stands as written.

## Evidence

## Harvest
