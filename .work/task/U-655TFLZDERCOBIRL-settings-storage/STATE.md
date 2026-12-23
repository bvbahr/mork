---
phase: execute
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
Coder on task/settings-storage, base 132ab31c; then one review, CI, and a merge as review fix 78:1.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
