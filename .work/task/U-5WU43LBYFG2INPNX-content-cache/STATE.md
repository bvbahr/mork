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
Part 2: `core/src/content/cache.rs` and its tests.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Part 1 (folders, `content_cache_entries`, identity doc): `cargo test -p mork-core --lib -- folders content::client
  identity` 16 passed locally; the Windows folder's test runs on CI's windows job.

## Harvest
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
