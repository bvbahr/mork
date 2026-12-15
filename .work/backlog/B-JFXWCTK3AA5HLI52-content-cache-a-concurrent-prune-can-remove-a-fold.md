---
created: 2026-12-12
---

# B-JFXWCTK3AA5HLI52 Content cache: concurrent placing fails with "File exists" under load

## Why
Two loaded suite runs on the build host failed placing a cache entry with "File exists" (OS error 17), reported as an unwritable cache. Under load the suite fails at random until the cache tolerates whatever concurrent operation causes it. Two causes are suspected and neither is proven; each reproduction may have its own:

- A concurrent prune in `core/src/content/cache.rs` can remove the test's private owner folder after `create_dir_all` meets it and before it is verified (task/bundle-wait's run 2, 2026-12-12).
- Two placings at once in one process collide on a path one of them creates, and the loser reports Unwritable instead of taking the winner's result; the create that is not idempotent is in `ContentCache::place` (2026-12-15, merge-check suite during server-full-early's merge, which does not touch the cache).

## Done-when
- A concurrent placing never reports Unwritable for a path that another placing or a prune made.
- The cache's concurrent tests, `content::cache::tests::placings_together_from_threads_leave_whole_entries_within_the_bound` included, pass under load, for example 200 runs beside a full suite.

## Notes
- Reproduction 1: task/bundle-wait's run 2 (2026-12-12), judged a real race by its review (agent-herder bundle-wait-review); the log is on the mork shelf under U-RES5UPKXPJ4REYQT. Keep the concurrent test that found it.
- Reproduction 2 (absorbed from B-R3UXH4M4RXVDEJUH): `placings_together_from_threads_leave_whole_entries_within_the_bound` failed once on the loaded build host, 2026-12-15, with `placed: Unwritable(".../content/0101…: File exists (os error 17)")`; run alone it passed 40 of 40.
- Confirm the cause of each before fixing; do not assume one race explains both.
