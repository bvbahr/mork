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
awaiting: owner
awaiting_since: 2026-12-26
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
Hold: The owner says: finish it with its two last faults mended and no further review, or drop the free checkout; and whether records alone during CI are enough (criterion 1)

Stopped at e2e10e12f, written and never compiled. After a round of fixes it was made narrower, and the last verification of that still found two faults of medium weight (main-free-verify-2-result.md among the shelf's briefs):
- The refusal for a merge without a log record offers two ways out, the command and a record written by hand, and for a review's fix both together count it twice. Taking the second way out of the text ends it.
- One test does not stop the run it means to stop.

Neither publishes untested code nor loses an edit; the verification found no way to either. The rule is that a change stops here, so the owner says which: finish it (the two mended, its tests run, no further review round), or drop the free checkout and keep only its two independent parts (a reused gate compares what lies outside `.work/`; a counted run stands for the local test).

The first criterion is met in part only: records can be committed during the wait, the next squash cannot. The log record goes on top of main and is pushed there, so a squash below it would be pushed without its turn. It is prepared on a branch and committed once `integrate` has ended. The owner is asked whether that will do; until then the criterion stands as written.

## Evidence

## Harvest
