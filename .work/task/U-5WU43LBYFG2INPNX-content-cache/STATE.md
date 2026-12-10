---
phase: finalize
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
Finalize: the verify's two fixes are green on CI, run 48461036994. The lead updates D-VJ4AJBXXRDPTBKNA's ref on main:
the allocation test is renamed `a_content_seed_footprint_fill_and_release_each_leave_no_net_heap` (it measures the
seed too); until then `dev-proc check` on this branch fails on that ref alone. Handoff to task 5 (the join's content stage), for the scripted client
(`server/tests/support/mod.rs`): each `ScriptedClient` holds its own cache in a `Scratch`, so no two tests share
entries; `load_content` seeds from the test content and loads by the seeded identity, and its `Untidy` notes fail
the test when not empty, as a cache only its own client touches has nothing it cannot tidy. Task 5 passes the server's fingerprint where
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
- The review's fixes, `b2dfb7be`: CI run 48457534903 green on linux and windows (locally first: 24 core cache and
  client tests, 5 C API tests):
  - Bounded, lossless notes: `CacheNotes` keeps at most `MAX_CACHE_NOTES` (8), each at most `MAX_CACHE_NOTE_BYTES`
    (a longer one, for a cache folder longer than the client lends, cut and marked `…`); a full call tidies no
    further and says so, so no failure it met goes untold. The content calls' `why` must hold
    `MORK_CACHE_WHY_BYTES` (16 KiB), else `BadArgument`, and carries the notes whole after the reason on every
    return, failures included. The owners' folders are read one at a time as the listing yields them, and no
    folder is read once the notes are full. Tests: `more_failures_than_the_notes_hold_stop_the_tidy_and_say_so`,
    `more_unreadable_folders_than_the_notes_hold_stop_the_scan_and_say_so`,
    `a_refused_entry_that_stays_is_noted_beside_the_loads_failure`,
    `a_content_call_with_a_why_short_of_the_caches_is_refused`,
    `a_measure_that_fails_says_what_the_cache_could_not_tidy_after_its_reason`.
  - Pruning reports every folder, listing and time it cannot read, with its path and the system's error; only a
    file or folder gone meanwhile is no failure. Test: `a_folder_or_time_the_scan_cannot_read_is_noted_and_passed_over`
    (an owner folder with no listing, one whose files cannot be looked at).
  - A placing that fails removes its own partial file and no other writer's:
    `a_placing_that_fails_removes_its_own_partial_and_leaves_another_writers`. A failed placing whose own cleanup
    fails too cannot be staged portably (the folder that refuses the removal refuses the file's creation first);
    the note path it takes is the one the load test covers.
  - The two-process test's writers meet at a start line (a file each, in the scratch folder) before they place.
  - End to end: `scripts/window-ui.sh` runs the windowed client with `--cache` a file: it must end with status 1,
    its log must say `the content cache in <file> cannot be written: <file>/content/…(os error N)`, which the run
    prints, and the not-started screen is shot to `window-ui-shots/cache-unusable/not-started.png` (CI's
    `shots-linux` artifact). On run 48457534903: the shot, http://rob1.lan:8765/_/s/5bvigm5o3h, shows "The game
    did not start" with the `cache_unusable` text and Quit; the log, http://rob1.lan:8765/_/s/mspr54mnb4, says
    `…/window-ui-cache-file cannot be written: …/window-ui-cache-file/content/install/<entry>.partial-13470-0: Not a
    directory (os error 20)`.
- Part 3 (`CacheUnusable`): `start_failure_texts_are_held_as_decline_texts_are` names `cache_unusable`; capi's lib
  tests (14) and mork-content's pass locally; the C UI test, which shows every failure's screen, runs on CI.
- Parts 4 and 5 (capi, C client, scripted client), `fee71c88`: CI run 48452583770 green on linux and windows: the
  C API tests (a seed placing `install/<full>.<protocol>` that the load reads, a seed into a file as cache
  `CacheUnusable` naming the folder and the system's error, an unknown identity `BadContent`/`MorkDecline_None`,
  `the_cache_folder_crosses_whole_or_not_at_all`), the allocation test now with the seed
  (`a_content_seed_footprint_fill_and_release_each_leave_no_net_heap`), the C UI test with `cache-unusable`.
- Perf line, `mise run deploy U-5WU43LBYFG2INPNX frame` on rob1, one run each, all valid (other processes at most
  4.9 % of the CPU against the 7 % limit); the frame run now requires the `content-seed` mark (`c36bdba7`). The
  three runs' console logs: http://rob1.lan:8765/_/s/cma7ps6off (the deploy log folder of the empty-cache run was
  overwritten by the full-cache run, of the same build):

  | run | content-seed | content-footprint | content-load | launch-to-first-frame |
  |---|---|---|---|---|
  | main `a83e5d1e` (no cache) | - | 40.9 ms | 12.2 ms | 1095 ms |
  | `498e6d0c`, empty cache | 1.06 ms | 17.5 ms | 11.0 ms | 3336 ms |
  | `498e6d0c`, cache at its bound (32: 31 entries added, older) | 0.50 ms | 15.8 ms | 10.6 ms | 257 ms |

  The seed, placing and pruning included, costs about a millisecond. Launch-to-first-frame swings 257 to 3336 ms
  across single runs while the content marks together stay under 60 ms of it: the spread lies outside the content
  calls, which these runs show and no more; what in the rest of the start it is (the window, the GPU, a first run
  after a build) one run each cannot tell. The full cache stayed at 32 entries after its run, with nothing the cache
  could not tidy. Parses at start are not counted by any instrument, so they were not measured; by the code, the
  seed parses the `--content` folder once, and footprint and load each parse the cache's entry once, as main's
  footprint and load each parsed the folder: one parse more at start. A count is the Harvest's backlog item.
- pi: review fix first, verify fix again, second verify merge; the branch merged with main green on CI 48464133393 (linux, windows) and merged to main in 694ac49c as tested

## Harvest
- [x] learning: placings that overlap may each let go of entries the other's scan counted, so the count after them
  can fall below the bound as well as rise above it; only the upper side is the design's, and the tests hold that.
- [x] perf: the seed costs 0.5 to 1.1 ms at start (empty and full cache), footprint 15.8 to 17.5 ms against main's
  40.9, load 10.6 to 11.0 against 12.2; launch-to-first-frame 257 to 3336 ms, its spread outside the content calls.
  One run each on rob1.
- [x] backlog: count the content parses at start (an instrument beside the content marks), so the one parse the seed
  adds is measured rather than read off the code; nothing pulls it now.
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
- 2026-12-10 CI green on parts 4 and 5 (run 48452583770); the perf line measured on rob1 (Evidence); the client
  manual names `--cache`; the handoff to task 5 written. Next: review and finalize.
- 2026-12-10 the review's fixes: bounded notes kept on every return and a `why` of `MORK_CACHE_WHY_BYTES`, every scan
  failure noted, the windowed client's end-to-end cache-unusable run, the two-process start line, another writer's
  partial kept; D-VJ4AJBXXRDPTBKNA's edit reverted for the lead. Next: CI, then the review's verify.
- 2026-12-10 CI green on the review's fixes (run 48457534903), the cache-unusable shot and log kept on the shelf.
  Next: the review's verify.
- 2026-12-10 the verify's fixes: the owners' folders streamed, not collected, and no folder read once the notes are
  full (regression test with 11 unreadable folders). Next: CI, then finalize.
- 2026-12-10 CI green on the verify's fixes (run 48461036994). Next: finalize.
- 2026-12-10 phase execute → finalize
