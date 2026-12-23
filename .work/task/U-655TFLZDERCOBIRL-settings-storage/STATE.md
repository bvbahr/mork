---
phase: finalize
parent: U-GDMOOBYYAQMSTGHX
owner:
  - BR
  - claude
created: 2026-12-23
success_criteria:
  - 'The view settings keep no heap of the core''s own while a session is open or between sessions: what they retain lies in the process block and is counted in its footprint, held by a test'
  - Saving a changed choice in play allocates nothing on the core's heap, held by the counting allocator
  - The measured scenarios judge the client's resident memory against 4 GiB on the reference machine, as the owner ruled on 2026-12-18
---

# task/settings-storage

## Purpose
The view settings pane brought heap of the core's own into play and between sessions, which the allocation decisions do not allow, and the measured memory limit on the reference machine never followed the owner's ruling.

## Scope
In: `core/src/view_choice.rs`, `core/src/draft.rs` and their use in `capi/src/state.rs`; the resident limit in `tools/harness/trials.json`.
Out: any change of what the pane offers, keeps or shows; the first-party exceptions of D-PSG42SGCEEZ762OS.

## Context & constraints
- Review 78's findings 1 and 2 (review-overarching-2026-12-23.md on the shelf), so it merges as a review's fix and is not counted.
- The choice's file is still replaced whole or not at all, and a file that cannot be read is still said to the player.


## Next
astra's review of 43006114; then main in, CI, and the merge as a fix to review 78's finding 1, which is not counted.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- task/settings-storage 43006114: criteria 1 and 2 by a_loaded_choice_holds_no_heap_and_a_keep_allocates_none, what_the_view_settings_retain_lies_in_the_process_block and the_choice_is_kept_once_it_differs_from_what_the_file_holds, each failing on 132ab31c (319 live bytes outside the block, 8 allocations a save); criterion 3 in trials.json. Check, analysis and the suite pass (2017 passed, 22 skipped). Windows: cross-compiled, three modules' tests under wine; CI's windows-run is still to say. The core struct grew 13,312 bytes.
- Reviewed (astra: two findings, both closed at 73a886d0) and merged at 0a8c4a13 as review 78's finding 1; the branch's CI 51211151875 and main's 51214234166 are green, windows-run among them.

## Harvest
- [x] backlog: other heap of the core lasts between sessions outside the block (the profiles folder's path, the pins, the content cache)
- [x] backlog: Draft and WholeFile are two ways to replace a file; net/trust.rs could move to WholeFile
- [x] learning: std::fs may allocate for a path, and showing a system io::Error always does, so code run in play needs prepared names and its own words for errors
- [x] decision: D-VJ4AJBXXRDPTBKNA cites core/src/view_choice.rs#KeptView
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
