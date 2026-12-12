---
phase: execute
parent: U-EX6NCONVBB2LK22F
owner:
  - BR
  - claude
created: 2026-12-12
success_criteria:
  - 'Each tool in the client content''s devtools list names its own key (content, rebindable), checked at load: unique among the tools, not the devtools key, not Escape; the base set binds every tool it lists (core content tests)'
  - While the panel is open, a tool's key toggles that tool as pressing its control does, and the key does nothing else (not the walk, not another binding); while the panel is closed, the key does what it did before (window UI scenario shots taken by key presses, and a client module test)
  - The panel shows each tool's key beside its words, in the UI script, so a modder changes how it reads with no code change (shot)
  - A tool the server does not grant ignores its key, and the panel still shows it as not granted (a shot on devtools-denied)
  - env -u MORK_OUT mise run check and mise run test pass on the branch tip
---

# task/devtools-keys

## Purpose
The owner tried the devtools (2026-12-12): they work, but must be 100% keyboard driven, so each item in the panel has its own key, live only while the panel is open. Arrow-and-Space navigation alone is not enough.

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
- 2026-12-12 initialized
- 2026-12-12 phase initialize → execute
