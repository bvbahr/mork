---
phase: finalize
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - A concurrent placing never reports Unwritable for a path that another placing or a prune made.
  - The cache's concurrent tests, `content::cache::tests::placings_together_from_threads_leave_whole_entries_within_the_bound` included, pass under load, for example 200 runs beside a full suite.
---

# task/cache-races

## Purpose
Placing an entry in the content cache never fails because another placing or a prune was at work, so loaded suites stop failing at random.

## Scope
In: placing and pruning in core/src/content/cache.rs, and their tests.
Out: what is cached, the bound, and loading.

## Context & constraints
An entry is placed by one rename and a prune removes empty owners' folders. A folder that truly cannot be made is still reported, after a bounded number of tries.

### Origin
Promoted from backlog: B-JFXWCTK3AA5HLI52 Content cache: concurrent placing fails with "File exists" under load

### Why
Two loaded suite runs on the build host failed placing a cache entry with "File exists" (OS error 17), reported as an unwritable cache. Under load the suite fails at random until the cache tolerates whatever concurrent operation causes it. Two causes are suspected and neither is proven; each reproduction may have its own:

- A concurrent prune in `core/src/content/cache.rs` can remove the test's private owner folder after `create_dir_all` meets it and before it is verified (task/bundle-wait's run 2, 2026-12-12).
- Two placings at once in one process collide on a path one of them creates, and the loser reports Unwritable instead of taking the winner's result; the create that is not idempotent is in `ContentCache::place` (2026-12-15, merge-check suite during server-full-early's merge, which does not touch the cache).

### Done-when
- A concurrent placing never reports Unwritable for a path that another placing or a prune made.
- The cache's concurrent tests, `content::cache::tests::placings_together_from_threads_leave_whole_entries_within_the_bound` included, pass under load, for example 200 runs beside a full suite.

### Notes
- Reproduction 1: task/bundle-wait's run 2 (2026-12-12), judged a real race by its review (agent-herder bundle-wait-review); the log is on the mork shelf under U-RES5UPKXPJ4REYQT. Keep the concurrent test that found it.
- Reproduction 2 (absorbed from B-R3UXH4M4RXVDEJUH): `placings_together_from_threads_leave_whole_entries_within_the_bound` failed once on the loaded build host, 2026-12-15, with `placed: Unwritable(".../content/0101…: File exists (os error 17)")`; run alone it passed 40 of 40.
- Confirm the cause of each before fixing; do not assume one race explains both.
- Again on 2026-12-23, on gpc21 in task/spacing's suite (8a167f6d with uncommitted fixes): placings_together_from_threads_leave_whole_entries_within_the_bound, File exists (os error 17), on the all-zero entry; six runs alone and the next full suite passed.


## Next
Merged; closed.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Mended in c3dd565e (task/cache-races). The cause: std's create_dir_all answers File exists when a prune removes the folder between its mkdir and its look at it; seen in a loop of its own and in the unmended binary. The two concurrent tests under a full suite's load, before and after in turns: 2 of 200 against 0 of 200, twice. Both new tests fail without the mend. check, analysis and the suite pass (2175). Not run on Windows yet: CI does that. The review found nothing in the change, and one older race, now in the backlog.
- Merged as 9e0cdeeb (branch 7c029111, CI 51422708187 green, its Windows run included; main's CI 51425915583).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] learning: create_dir_all is not safe beside a remove_dir: it can answer File exists for a folder that is gone
