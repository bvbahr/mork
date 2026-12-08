---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - 'Content values say they are invalid in one shape: every fault() and free check_* becomes a validate method returning Result, check_for_tick takes the same shape naming what it checks against, entry_key and file_name read as verbs, ranged and between are one name'
  - capi/src/state.rs checks content in that one shape; no behaviour or message a test pins changes except by name
  - CI (linux, windows) is green
---

# task/validate-one-way

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-62M65JDQVDYBTNON One way for content values to say they are invalid

### Why
Content values say whether they are valid in several shapes: validate() returning Result across content, fault() returning Option on MorkBlockTable (core/src/world/block.rs) and twice in core/src/world/worldgen.rs, free check_* functions, a check_for_tick method, and entry_key and file_name validating under a noun. capi/src/state.rs mixes validate and fault in one condition. One way of doing one thing is a pillar; validate wins by count and composes with ?.

### Notes
From the overarching reviews of 2026-12-08 (part 3; the second's P10 widened it).
- Every fault() becomes validate().
- The free functions on a repr(C) content struct (check_pump_limits, check_remote_easing in core/src/content/client.rs; check_player_text) take the shape MorkHabitus::validate has, a method, or the reverse, one way for structs of equal standing; check_for_tick (core/src/content/habitus.rs, core/src/content/actors.rs) says what it checks against in the same shape.
- entry_key (core/src/content/mod.rs) and file_name (core/src/content/actors.rs) validate and read as nouns.
- ranged (habitus.rs) is between (mod.rs) for f32, with the same message under another name: one name.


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
- 2026-12-08 phase initialize → execute
