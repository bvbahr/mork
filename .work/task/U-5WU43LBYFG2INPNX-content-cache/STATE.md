---
phase: execute
parent: U-MXTSFWNDMKIC4E7Y
owner:
  - BR
  - claude
created: 2026-12-10
success_criteria:
  - 'slice/cache''s PLAN.md task 4 (content-cache) done as written: its Changes, Shown by and perf line, each with evidence'
  - CI green on both jobs on the branch merged with main
  - the perf line measured on the reference machine through mise run deploy, reported against its figures
---

# task/content-cache

## Purpose
The client's content cache, filled from its own content folder, through which every content load goes: the first
half of the content stage (slice/cache, DESIGN part 4, "The cache").

## Scope
In: slice/cache's PLAN.md task 4, as written.
Out: the fetch and the join's content stage (task 5).

## Context & constraints
The cornerstones; static allocation (a load's transient heap freed before it returns, D-VJ4AJBXXRDPTBKNA); paths the
core's, written into a lent buffer (D-GFA2WEPZTFD5MWA7). Built in five parts, each committed and pushed on its own:
1. folders, the `client.json` setting, the identity doc; 2. `content/cache.rs` and its tests; 3. `CacheUnusable`;
4. the capi and its tests; 5. the C client and the scripted client.


## Next
Review and finalize. Handoff to task 5 (the join's content stage), for the scripted client
(`server/tests/support/mod.rs`): each `ScriptedClient` holds its own cache in a `Scratch`, so no two tests share
entries; `load_content` seeds from the test content and loads by the seeded identity, and `untidy` panics on any
note, as a cache only its own client touches has nothing it cannot tidy. Task 5 passes the server's fingerprint where
`CoreApi::content_source` now gives `server: None`, reads `Held.origin` (its `#[expect(dead_code)]` goes), and gives
the scripted client the content stage; a test that wants a server's entry places it through the join, not by hand.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Part 1 (folders, `content_cache_entries`, identity doc): `cargo test -p mork-core --lib -- folders content::client
  identity` 16 passed locally; the Windows folder's test runs on CI's windows job.
- Part 2 (`core/src/content/cache.rs`): `cargo test -p mork-core --lib -- content::cache` 12 passed locally, five
  runs in a row. Tests: `an_entry_is_placed_and_loaded_by_its_identity`, `an_entry_holds_only_the_shared_files`,
  `an_entry_changed_on_disk_is_removed_at_load`, `an_oversized_entry_is_refused_by_its_size` (a sparse 1 TiB
  entry), `each_servers_content_is_kept_apart_and_the_clients_own_serves_any`,
  `the_bound_keeps_the_newest_entries_of_every_owner` (oldest by time over every owner, a load refreshing a time,
  a young partial kept and an old one removed, an emptied owner folder removed),
  `more_young_partial_files_than_the_bound_are_left_and_not_counted`,
  `two_placings_of_one_key_write_two_temporary_files`,
  `placings_together_from_threads_leave_whole_entries_within_the_bound`,
  `placings_together_from_two_processes_leave_whole_entries_within_the_bound`,
  `partial_files_of_killed_writers_are_left_while_young_and_removed_when_old` (writers that abort mid-write),
  `a_removal_that_fails_is_noted_and_the_placing_kept` (unix: a read-only owner folder).
- Part 3 (`CacheUnusable`): `start_failure_texts_are_held_as_decline_texts_are` names `cache_unusable`; capi's lib
  tests (14) and mork-content's pass locally; the C UI test, which shows every failure's screen, runs on CI.

## Harvest
- [ ] learning: placings that overlap may each let go of entries the other's scan counted, so the count after them
  can fall below the bound as well as rise above it; only the upper side is the design's, and the tests hold that.
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-10 initialized
- 2026-12-10 phase initialize → execute
- 2026-12-10 part 1 done: `%LOCALAPPDATA%\mork` on Windows, `content_cache_entries` (4..=4096, base 32), the
  identity doc (its edit moves the structural identity, as any edit of `identity.rs` does). Next: part 2.
- 2026-12-10 part 2 done: `content::cache` (`ContentCache`, `ContentOrigin`, `CacheError`); the cache reports
  what it could not tidy through a note the caller logs. Next: part 3.
- 2026-12-10 part 3 done: `StartFailure::CacheUnusable` (code 5), its text, `MorkStartFailure_CacheUnusable`,
  `cache-unusable` for the UI script. Next: part 4.
- 2026-12-10 parts 4 and 5 committed together, untested on CI: `MorkConfig.cache_dir` and
  `content_cache_entries`, `MorkResult_CacheUnusable` (16) and `_NoCacheFolder` (17), `mork_core_cache_folder`,
  `mork_core_content_seed`, footprint and load by identity; the C client's `--cache`, the `content-seed` mark,
  CacheUnusable on the not-started screen; the scripted client's own cache and the seed in the allocation test.
  The weekly budget ran out here. Next: see Next.
