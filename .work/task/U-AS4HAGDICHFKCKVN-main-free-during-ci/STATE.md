---
phase: finalize
parent: U-H5C44NOYC7ZSJ7F6
owner:
  - BR
  - claude
created: 2026-12-26
success_criteria:
  - the gate runs in the branch's own worktree without the lock on main, and `integrate` merges only the code that passed it
  - once a merge is pushed, records and the next squash go on main without waiting for its CI, and the merge's log record is on origin's main within a minute or two
  - a second code merge may be pushed while the first one's CI still runs. Each merge has its own run, and one that ends red is told at the next merge and before a review is logged
  - what guards the push holds as before (clean, at the merge's commit, the gate accounted for, the count of merges since the last review)
  - '`scripts/integrate-test.sh` covers a second merge during the first one''s CI, a red run told later, also one that ends just before a review is logged, and a commit on main by the other leads in between'
---

# task/main-free-during-ci

## Purpose
While CI runs on a merge, 14 to 23 minutes, `integrate` holds the main checkout: a commit there meanwhile, records too, stops it. So neither lead can write a record or prepare the next merge. About 8 of 51 hours went by so (measured 2026-12-26), and the owner agreed the same day to have it changed. It unblocks milestone/horde, whose merges wait on each other.

## Scope
In: DESIGN.md: the gate outside the lock and its note, the comparison without `.work/`, no wait for CI, both pushes, the look at main's runs. A counted run on the measuring host in place of the local `mise run test` is out: the design doesn't need it.
Also in, from B-Y6HVTY7KHMN6UZE2, dropped into this unit: a project log without its last newline is refused before the push; AGENTS.md says who writes a review's record; `integrate` pushes to `github` itself (that item said one push to origin reaches both, but in this clone origin is gitea alone).
Out: how long CI takes; pruning a branch whose records differ from main's. It stays kept and reported, as before: whether main holds all of a branch's records was got wrong twice (a renamed file), and a wrong answer deletes them.

## Context & constraints
- The log record goes on top of whatever main holds by then.
- Records of either lead undo a branch's gate today, since whole trees are compared. Five counted runs on the measuring host took 356 to 424 s with their builds, `mise run test` in a gate here 6 to 20 min.
- The judgements stay in the harness and the steps in the script (D-SW75FPCZYXXXX77O). D-DOPSLJLRFM5PMA55 says what a gate is and is amended with this change.
- Support work: it takes the lead's one compiling place only between two steps of the horde.

## Next
Done; to be closed.

## Evidence
- Review: astra found five things (three high), all closed; its one verification found a new high one, the printed recovery commands pushing past the guard. The commands were taken out (8dec7405e), which no reviewer has read; the harness and `integrate-test.sh` cover the messages.
- `mise run gate` passed at 3689d638 in 5 min 41 s, without the lock. `integrate --check` and `integrate` took the squash bdc362f6 on that note, over other leads' records.
- First merge by the new way, 2026-12-27, load 10 to 15: the lock held 314 s (04:14:50 to 04:20:04), then 24 s for a second run, as the first stopped at the log's commit. Before: 6.8 minutes from the squash to the log line, CI not waited for, and 14 to 23 more with it.
- The run stopped after its pushes was run again at the same commit and finished, each step done once.
- `integrate-test.sh` covers a second merge during the first one's CI, red runs told later and just before a review, and others' commits in between. No real second merge during CI yet.
- The log line before the size line, merged as 807ae8d9 on 2026-12-27, reviewed by astra (two medium, two low, all closed in one verification). By its own way: pushed to origin at 05:26:22 and to github at 05:26:24, the log line on origin at 05:26:50, 28 s after the push where it took minutes before. The lock was held 194 s, 135 of them for the size line's builds; the merge before it, 11 minutes earlier, held it 334 s.
- A real second merge during the first one's CI: 807ae8d9 was pushed while run 52055527253 of 9ef26507 was under way. Each has its own run (52056628299), and both ran at once.
- `integrate-test.sh` runs its 78 cases in six groups: 12.4 s at best on the measuring host, 20.9 before.

## Harvest
- [x] backlog: main-runs and `integrate` say what github lacks and not how to mend it; a printed command must begin with `mise run hooks --check pre-push &&`
- [x] backlog: `scripts/integrate-test.sh` takes 24 to 37 s on the measuring host, twice what it did; split it if the suite needs the room. Split with 807ae8d9.
- [x] backlog: the gate's notes in the clone's `mork-gate` folder are never pruned
