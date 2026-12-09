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
CI on task/stalled-names; then the lead's review and merge.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1 (the stall is "stalled"): `ServerStats::steps_stalled` / `builds_stalled` and their recorders `step_stalled` / `builds_stalled` (server/src/stats.rs), `Pilot::stall` and its doc (server/src/pilot.rs), the call in `Sim::step_player` (server/src/sim.rs), the tests `a_stalled_player_builds_nothing`, `a_stall_never_refuses_a_client_that_stamps_within_the_lead`, `a_stall_refuses_no_input_of_a_client_that_stamps_the_full_lead`, and the readers in server/tests/world.rs (`stalled_walking`, "stalled for chunks", "ignored (… stalled …)") and server/tests/allocation.rs. Printed lines: "residency: steps stalled {} load overruns {}" and "builds: … ignored {} while stalled". No script, mise task or doc parses either line (rg over scripts/, mise-tasks/, client/, AGENTS.md, PILLARS.md); scripts/dig.sh greps only the client's own "builds:" line.
- Criterion 2 (no name means both): the uses of "held" that meant neither the chunks nor the stall have words of their own: `seats_held` → `seats_taken` (its recorder was already `seat_taken`) and "a client that holds a seat" → "has a seat"; chunk asks and inputs "held back" → "pushed back" (the counters are `*_pushbacks`), the network task's `held` want → `pushed_back` (server/src/session.rs); the sim's want waiting for an answer slot, `Client::held` → `Client::deferred` (server/src/sim.rs); the test peer's `holds_the_server_back` → `blocks_the_server` (core/src/net/test_peers.rs; QUIC's own word, `stream_data_blocked`); "a held input" / "hold its last input" (the standing intent) → "stays its intent" (core/src/content/server.rs); pilot.rs's "a late one holds the ones after it back" and "held at tick". Left as they are, in neither sense of this call: "held to" a bound or budget, the client's keys held (client/src/walk.c, the scenario tests' `hold(client, input, ticks)` helper), a camera's viewpoint hold (`hold_ms`), and the residency's `hold` of a chunk (the chunk sense).

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] decision: D-WBK5FRXWG7ZVCJJW's Consequences: the stall's rename is done (task/stalled-names), no longer "still B-ZKWRP2FZLCXJGR5U's"; add to the Decision's held/stalled bullet the words the other senses took: a seat is taken (`seats_taken`), a want or input that finds its ring full is pushed back (`want_pushbacks`, `input_pushbacks`), a want with no answer slot yet is deferred, and a peer whose flow-control window stopped blocks the server; add refs `server/src/pilot.rs#Pilot::stall` and `server/src/stats.rs#ServerStats`.
- [ ] process: the open units task/steady-ticks-flake (STATE.md, `Pilot::hold`) and task/keys-stop (STATE.md, "steps held") still name the old words in their own docs; the overarching reviews of 2026-12-08 quote them as history and stay.

## Log
- 2026-12-09 initialized
- 2026-12-09 phase initialize → execute
- 2026-12-09 renamed the stall to stalled across server, tests and comments; seats taken, pushed back, deferred and blocks for the other senses
