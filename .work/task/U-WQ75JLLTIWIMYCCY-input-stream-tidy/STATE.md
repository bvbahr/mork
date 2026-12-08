---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-08
success_criteria:
  - pump_current waits on a tick read from the server after the wait (or until the tick stops advancing), so it cannot settle on a stale tick when the event ring fills
  - One helper takes a per-client action in server/tests/allocation.rs (stand_for folded into pump_for or pump_doing), as support/mod.rs's pump_doing does
  - '''Inputs only'' is held in one place: carry_inputs has no unreachable arm and Inputs::next does not repeat read_message''s decode'
  - The nits are fixed (refused_as_a_breach's doc, InputWriter::finish and reset errors, pump_current's unwrap_or) and CI is green
---

# task/input-stream-tidy

## Purpose
TODO: why this unit exists, in one or two sentences.

## Scope
In: TODO
Out: TODO

## Context & constraints
TODO: what is already true, what must stay true, resources available.

### Origin
Promoted from backlog: B-RX4RYV6EPQ253CC6 Tidy task/input-stream after its review

### Why
TODO: the need or problem, and who has it.

### Notes
Fable review of f4b529d..1740857 (merged as 72421a5), should-fixes:
- pump_current (server/tests/world.rs:1203) can settle on a stale tick: one pump handles 64 events, eight players fill the 512-slot event ring in about 57 ticks and last_tick freezes; anchor on a tick read from the server after the wait, or pump until the tick stops advancing.
- stand_for duplicates pump_for (server/tests/allocation.rs:130-150); one helper taking a per-client action, as pump_doing does in server/tests/support/mod.rs.
- "inputs only" is held twice: Inputs::next (core/src/net/server.rs:316) yields only inputs, so carry_inputs' None arm (server/src/session.rs:155) is unreachable, and next repeats read_message's decode; keep one place.
- Nits: refused_as_a_breach's doc (server/tests/scenarios/inputs.rs:22) overstates what is checked; InputWriter::finish and reset in core/src/net/test_peers.rs discard their errors; pump_current's unwrap_or(0) against the file's expect style.


## Next
Once task/ci-budget is on main: merge main in, CI, merge (this lands fit's merge too); then finalize fit and this task.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Worker at cec764d (on merge/fit, main merged as c7d4746; tidy 6cd30d8): pump_current reads ServerStats::last_tick() and pumps until every player heard it; one pump_for(clients, span, each) in allocation.rs (stand_for gone, play_span folded in); Inputs::next returns a Move (moved into core) and holds the first-byte check and decode together, carry_inputs' dead arm and move_of gone; refused_as_a_breach's doc; InputWriter::finish/reset return Result. CI 47949706853 green, linux and windows, 372 tests, suite 115 s (this run includes fit's merge, which went 122 and 126 s on its own two runs). Fable review running; if sound, merging this branch lands fit's merge too.
- Fable review (2026-12-08): merge as is. last_tick() == Clock.tick (no off-by-one; after an overrun it names the last skipped period, so the >= wait ends a tick later), pump_current bounded by STEP_LIMIT, breach handling unchanged, the heap test's floors still like for like. Should-fixes sent: core's type named Input (not Move) with the server's words aligned, last_tick's doc, a long line.
- Should-fixes at 4031a59 (records eea3d75): core's type is Input, the server says input throughout (lane.inputs, input_room, Sim::take_inputs, ServerStats::input_pushbacks), last_tick's and pump_current's docs follow Clock.tick, session.rs rewrapped. CI 47951968872: every step passed (372/372, Rust 74.9 s) but the suite took 138 s of 120: red on the budget alone, which task/ci-budget splits per the owner's call.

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
