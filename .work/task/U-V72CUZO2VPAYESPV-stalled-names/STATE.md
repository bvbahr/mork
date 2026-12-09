---
phase: execute
parent: U-BG2G5L2AFA3Y5FQD
owner:
  - BR
  - claude
created: 2026-12-09
success_criteria:
  - a step or build waiting for its chunks is 'stalled' everywhere (code, tests, comments, printed counters, docs); 'held' means only the chunks a peer keeps
  - no name means both
  - CI green
---

# task/stalled-names

## Purpose
Carry out the owner's naming call (D-WBK5FRXWG7ZVCJJW, 2026-12-09): a step or build that waits for its chunks is stalled, and "held" is left to the chunks a peer keeps.

## Scope
In: a rename only, across the repo: server counters, `Pilot`'s function, tests, comments, printed counter lines and docs that mean the stall; the uses of "held" that mean neither sense (`seats_held`, inputs and chunk asks "held back") get words of their own.
Out: any change of behaviour; "held" in the chunk sense; records other than this unit's (their edits go to Harvest).

## Context & constraints
Based on merge/batch7, whose server/tests/allocation.rs reads `builds_held`. "Stalled" already names a client whose flow-control window stopped (core/src/net/test_peers.rs), the same sense of a thing that waits.

### Origin
Promoted from backlog: B-ZKWRP2FZLCXJGR5U A step that waits for its chunks is stalled: steps_held, builds_held and Pilot::hold take the word

### Why
"Held" names two things in the same server files: the chunks a peer keeps ("every chunk the sim wants held is held", `build::Denied::NotHeld`, the client's held volume) and a step or build that waits for those chunks (`steps_held`, `builds_held`, `Pilot::hold`, "the player is held"), so a step is "held" until its chunks are "held". The owner gave "held" to the chunks and "stalled" to the waiting step (D-WBK5FRXWG7ZVCJJW); until the code follows, readers and agents copy the old names.

### Notes
Owner, 2026-12-09 (drive-calls/2026-12-09-backlog-curation): a waiting step is stalled; "held" stays the chunks. A rename only, where a name means the stall:
- server/src/stats.rs: `steps_held` and `step_held`, `builds_held` and its doc ("builds made while their player was held"), and the printed "ignored … while held"; the chunk sense beside them ("every chunk … that the sim wants held is held") stays.
- server/src/pilot.rs: `Pilot::hold`, its doc ("a player held for …"), the "a hold makes an input wait" comment and the test `a_held_player_builds_nothing`.
- server/src/sim.rs: the call into `Pilot::hold` and the tests' "it has a hold" and `steps_held` assertions; "a player builds only in a held chunk" and "the player walks once its chunks are held" are the chunk sense and stay.
- server/tests/world.rs: reads `steps_held` (into `held_walking`) beside "held volume" in the chunk sense.
- task/keys-stop adds a printed "residency: steps held … load overruns …" line to `ServerStats`' Display (server/src/stats.rs); it is renamed with the rest, whichever merges first.
- Neither sense: `seats_held` (seats taken now) and "chunk asks / inputs held back" (a full ring) in server/src/stats.rs. Suggested: a word of their own (for example seats_taken), so "held" is left to the chunks; the word chosen is added to D-WBK5FRXWG7ZVCJJW.
- "Stalled" already names a client whose flow-control window stopped (core/src/net/test_peers.rs, join_and_stall, STALLED_WINDOW; "a client that stalled" in server/src/pilot.rs): a thing that waits, the same sense.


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
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
