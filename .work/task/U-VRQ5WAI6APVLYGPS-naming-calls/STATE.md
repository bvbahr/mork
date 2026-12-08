---
phase: initialize
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - The join's refusal is 'declined' everywhere (wire, connection state, stats, C API, UI stage, content file and its types; JoinRefusal, content/local/refusals.libsonnet (compiled refusals.json), UI_STAGE_REFUSED follow); 'refusal' is a want the server will not answer; build::Denied stays; capi::Refusal (a C API call that did not succeed) takes a name that is neither
  - 'The player''s key folder is ''player'': --player, player_dir, NoPlayerKey and their kin; ''identity'' keeps only content and build identity'
  - '''view'' stays for the C API''s borrowed snapshot and the UI''s view model; the named camera ones are viewpoints; content/local/view.libsonnet (compiled view.json) and its types are the look (owner call: look-word); the chunk volume is the view distance (view_horizontal_m and kin)'
  - The memory block has one name, the process block (not core block or the client's block); the voxel's block keeps its name
  - The client's held volume is the held volume, not a window (replica and its docs)
  - 'bool no longer crosses the C API: trusted in mork_core_trust and opaque in MorkBlockTable are u8, checked like every other input; MORK_API_VERSION bumps'
  - Records and PILLARS use the new words; CI green
---

# task/naming-calls

## Purpose
Apply the owner's naming calls of 2026-12-08 (drive-calls/2026-12-08-overarching.ask.json; the review's part 3, N1-N4, N9) across code, comments, docs, content and records, one term for one thing. Starts once slice/fit and slice/content are on main (both rename and move much of the same code).

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-08 initialized
- 2026-12-08 records sweep 2: criteria name the content sources, content/local/*.libsonnet
