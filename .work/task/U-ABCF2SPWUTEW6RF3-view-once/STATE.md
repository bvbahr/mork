---
phase: execute
parent: U-EX6NCONVBB2LK22F
owner:
  - BR
  - claude (agent2)
created: 2026-12-17
success_criteria:
  - content/local states its view distance once, every number in metres; the server's and client's view distances, the coarse steps and the fog derive from it, and trial's view sets state theirs through the same function
  - The base set and every trial-view set compile to the same files as before
  - The client's join log and its profile state the view distance in metres (horizontal, vertical, coarse steps) and the fog
---

# task/view-once

## Purpose
The owner tunes the view distance by hand; three files that must agree broke the build when one was missed, and a
profile the owner sends does not say which view distance it ran with.

## Scope
In: one content function, beside the sets' other shared code, that shapes the server's and client's view distances,
the coarse steps and the fog from one statement in metres: horizontal, vertical, the coarse steps and the fog's start,
the fog ending at the horizontal distance. `content/local` states its numbers once through it; trial's
`view(metres)` passes its own fractions and its own 48 m vertical, so a change to the base set's view distance moves
no trial rung. Metres stay metres in content: rounding to chunks stays the core's (`reach_chunks`). The horizontal and
vertical view distances and the coarse steps cross the C API in metres as new settings fields (fog already does), and
the client's join log, beside "seeing N chunks each way", and the profile text state them with the fog.
Out: changing the base set's view distance or its proportions (B-B7RWPX6ZUJP6KEZQ); a load-time check of client
against server, which the announcement cannot carry.

## Tests
- No new test. The build's existing refusal of a client that keeps more chunks or columns than the server lets it
  follow (`ClientWorldContent::validate_against_server`, run by `core/src/content/local.rs` `validate_folder`, tested
  in `tools/content/tests/rules.rs`) stays the check: it judges counts, which is what a server refuses, and sets that
  overlay `client.json` alone still need it.
- Evidence: the compiled `base` and `trial-view-*` sets diffed before and after; a run's join log and a profile.

## Context & constraints
- The base set's numbers stay as they are (128 m across, 48 m up and down, coarse at 48 and 96 m, fog 80 to 128 m).
- D-WBK5FRXWG7ZVCJJW's words: "view distance", never "view", which is `MorkView`, the UI's view model and `view.json`;
  "base", not "shipped". The function's name must not collide with `content/local/view.ts`.
- D-WAITJHUJJGGWCIPM: the new settings fields regenerate the C header.
- Suite at budget (151 of 151 s): no new server or scenario.

### Origin
Promoted from backlog: B-7PLIIU5E2HYBKCCN View distance stated once in content, and logged at join

### Why
The server's and client's view distance must agree and are repeated in `content/local`'s server.ts and client.ts, with
the fog in view.ts; the owner's edits broke the build on the vertical one. The trial sets already derive all of it
from one number (`content/sets/trial.ts`, `view`). The client log states the view distance in chunks only, rounded up
from metres, and the profile not at all, so a profile the owner sends does not say which metres, coarse steps or fog
it ran with.

### Notes
- The owner works on it from the agent2 session (2026-12-17), after B-BBB26RYES4MQHNOY; plan on the shelf, handoff/2026-12-17-agent2-plan.md
- Design review (2026-12-17, Opus, read-only), fixes folded in above; the owner ruled (2026-12-17) that the statement
  holds explicit metres rather than fractions, and that the profile states the view distance as the join log does.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Built and gated on the branch; waits for review and the lead's merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Compiled sets before and after: `mise x -- scripts/content.sh` before the content change, the 60 compiled sets
  (`base` and every `trial-view-*` among them) copied to a scratch folder, compiled again after, then
  `diff -r <before> <MORK_OUT>/content`: no output, identical.
- Gate on the branch: `mise run check`, `mise run analysis` and `timeout 10m mise run test` pass; the suite took 121 s
  of its 151 s budget (unmeasured, on the build host).
- Join log, from the suite's window play run on the `short-view-distance` set (16 m, coarse and fog kept from base):
  `holding a session of 15407744 bytes, seeing 2 chunks each way and 2 up and down: 16 m each way and 16 m up and down, coarser from 48 m and 96 m, fog from 80 m to 128 m`
- Profile, from the same run, two parts after `content`:
  `view-distance-m 16 16 coarse 48 96` and `fog-m 80 128`; the harness reads them as parts (`tools/harness/src/profile.rs`).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- perf: the new settings fields, the config's three and the join log's and profile's extra text are read once at
  start, at a join and at a profile's write, never per frame: no cost; no work not done, no gap left.

## Log
- 2026-12-17 initialized
- 2026-12-17 phase initialize → execute
- 2026-12-17 design reviewed; owner's rulings on metres and the profile folded into scope
