---
created: 2026-12-15
---

# B-R3UXH4M4RXVDEJUH Two placings at once in the content cache collide on a path one of them creates

## Why
`content::cache::tests::placings_together_from_threads_leave_whole_entries_within_the_bound` failed once in a merge-check suite on the loaded build host. That was 2026-12-15, during server-full-early's merge, which does not touch the cache. Run alone, the same test passed 40 times out of 40.

    placed: Unwritable(".../content/0101…: File exists (os error 17)")

When two placings run at once in one process, they collide on a path that one of them creates. The loser then reports the cache as unwritable instead of taking the winner's result. The create that is not idempotent is in `ContentCache::place` (core/src/content/cache.rs).

## Done-when
- A concurrent placing never reports Unwritable for a path that another placing made.
- The test passes under load, for example 200 runs beside a full suite.

## Notes
TODO
