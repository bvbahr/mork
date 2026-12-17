---
phase: execute
parent: U-EX6NCONVBB2LK22F
owner:
  - BR
  - claude (agent2)
created: 2026-12-17
success_criteria:
  - content/local states the view distance once; server, client, coarse steps and fog derive from it, and the build refuses a client distance beyond the server's
  - The client logs the view in metres, its coarse steps and fog at join
---

# task/view-once

## Purpose
The owner tunes the view distance by hand; three files that must agree broke the build when one was missed, and a
profile the owner sends does not say which view it ran with.

## Scope
In: one content module that derives the server's and client's view distances, the coarse steps and the fog from one
statement of the view, used by `content/local` and by `content/sets/trial.ts`'s `view(metres)` alike; the content
build refusing a client view beyond the server's; the client's join log stating the view in metres, its coarse steps
and its fog.
Out: changing the shipped view or its proportions.

## Context & constraints
- The base set's numbers stay as they are (128 m across, 48 m up and down, coarse at 48 and 96 m, fog 80 to 128 m).
- D-WBK5FRXWG7ZVCJJW's words for the view distance and its near part.
- Suite at budget (151 of 151 s): extend existing checks, no new server or scenario.

### Origin
Promoted from backlog: B-7PLIIU5E2HYBKCCN View distance stated once in content, and logged at join

### Why
The server's and client's view distance must agree and are repeated in three files of `content/local` (server.ts, client.ts, view.ts); the owner's edits broke the build on the vertical one. The trial sets already derive all of it from one number (`content/sets/trial.ts`, `view`). The client log states the view in chunks only, so a profile the owner sends does not say which metres, coarse steps or fog it ran with.

### Done-when
- content/local states the view distance once; server, client, coarse steps and fog derive from it, and the build refuses a client distance beyond the server's
- The client logs the view in metres, its coarse steps and fog at join

### Notes
- The owner works on it from the agent2 session (2026-12-17), after B-BBB26RYES4MQHNOY; plan on the shelf, handoff/2026-12-17-agent2-plan.md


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
- 2026-12-17 initialized
- 2026-12-17 phase initialize → execute
