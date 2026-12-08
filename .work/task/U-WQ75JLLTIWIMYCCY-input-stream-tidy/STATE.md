---
phase: finalize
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
Settle the should-fixes the review of task/input-stream left, so that the input stream's rule and the tests around it are each held in one place.

## Scope
In: pump_current's anchor; one timed pump helper in the allocation test; "inputs only" held by `Inputs::next` alone; the review's nits.
Out: any change to the protocol or to what the server accepts.

## Context & constraints
The input stream takes only inputs and refuses another message at its tag (D-Y44D3GMEBBFV7MLS); inputs go into a fixed ring of their own (D-NQZOY45L24TQMRQ7); tests run under nextest (D-LBWFFPODJ6TRMWGB). Based on merge/fit, which touches the same test files.

### Origin
Promoted from backlog: B-RX4RYV6EPQ253CC6 Tidy task/input-stream after its review

### Why
A test that can settle on a stale tick, a rule held twice across crates with an unreachable arm between them, and two helpers for one loop are debt the next change to the input stream would pay.

### Notes
Fable review of f4b529d..1740857 (merged as 72421a5), should-fixes:
- pump_current (server/tests/world.rs:1203) can settle on a stale tick: one pump handles 64 events, eight players fill the 512-slot event ring in about 57 ticks and last_tick freezes; anchor on a tick read from the server after the wait, or pump until the tick stops advancing.
- stand_for duplicates pump_for (server/tests/allocation.rs:130-150); one helper taking a per-client action, as pump_doing does in server/tests/support/mod.rs.
- "inputs only" is held twice: Inputs::next (core/src/net/server.rs:316) yields only inputs, so carry_inputs' None arm (server/src/session.rs:155) is unreachable, and next repeats read_message's decode; keep one place.
- Nits: refused_as_a_breach's doc (server/tests/scenarios/inputs.rs:22) overstates what is checked; InputWriter::finish and reset in core/src/net/test_peers.rs discard their errors; pump_current's unwrap_or(0) against the file's expect style.


## Next
Close: merged to main as 210b31e, harvest done.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: `pump_current(server, players)` (server/tests/world.rs) waits until every player has heard `server.stats().last_tick()`, read after the residency wait; `ServerStats::last_tick` (server/src/stats.rs) is `ticks + missed_ticks`, the number of the tick last ended or of the last period skipped since (D-ACRGUUGY43XFEXGW), which clients hear, or the next tick if it was a period skipped. The next tick's number exceeds it, so the wait always ends. No `unwrap_or` is left.
- Criterion 2: server/tests/allocation.rs has one `pump_for(clients, span, each)`, doing `each` before every client's pump; the standing warm-up, the leave-and-join's idle pumps and `play_span`'s walking span all go through it (`stand_for` and `play_span`'s own loop are gone).
- Criterion 3: `Inputs::next` (core/src/net/server.rs) returns an `Input`, the input record moved from server/src/lane.rs (where it was `Move`) into core beside it; the tag filter and the decode into an `Input` are both there, and the arm that is not an input is reachable (an input that does not decode). `carry_inputs` (server/src/session.rs) has no message arm and `move_of` is gone. The server names the same value input throughout: `lane.inputs`, `input_room`, `Sim::take_inputs`, `ServerStats::input_pushbacks` (was `move_pushbacks`), and the `input` variables of `carry_inputs` and `take_inputs`.
- Criterion 4: `refused_as_a_breach`'s doc says what it checks (the breach, the seat freed alone, the stranger who joined first still hearing ticks); `InputWriter::finish` and `reset` return `Result<(), Failure>` and the scenarios expect them.
- Local, targeted: clippy clean over the workspace; `cargo nextest run -p mork-server --release` on the input scenarios, the allocation binary, pilot's units and `eight_players_building_at_every_tick_hold_the_tick_budget`: 25 passed.
- CI run 47949706853 on 6cd30d8: success, linux and windows; the suite 115 s of its 120 s budget (nextest 372 passed in 65.6 s).
- CI run 47951968872 on 4031a59 (renames and docs only): windows success; linux every check passed (nextest 372 passed in 74.9 s, client, ui and asan all ok) but the suite took 138 s of its 120 s budget, runner variance against the 115 s of the run before.
- Worker at cec764d (on merge/fit, main merged as c7d4746; tidy 6cd30d8): pump_current reads ServerStats::last_tick() and pumps until every player heard it; one pump_for(clients, span, each) in allocation.rs (stand_for gone, play_span folded in); Inputs::next returns a Move (moved into core) and holds the first-byte check and decode together, carry_inputs' dead arm and move_of gone; refused_as_a_breach's doc; InputWriter::finish/reset return Result. CI 47949706853 green, linux and windows, 372 tests, suite 115 s (this run includes fit's merge, which went 122 and 126 s on its own two runs). Fable review running; if sound, merging this branch lands fit's merge too.
- Fable review (2026-12-08): merge as is. last_tick() == Clock.tick (no off-by-one; after an overrun it names the last skipped period, so the >= wait ends a tick later), pump_current bounded by STEP_LIMIT, breach handling unchanged, the heap test's floors still like for like. Should-fixes sent: core's type named Input (not Move) with the server's words aligned, last_tick's doc, a long line.
- Should-fixes at 4031a59 (records eea3d75): core's type is Input, the server says input throughout (lane.inputs, input_room, Sim::take_inputs, ServerStats::input_pushbacks), last_tick's and pump_current's docs follow Clock.tick, session.rs rewrapped. CI 47951968872: every step passed (372/372, Rust 74.9 s) but the suite took 138 s of 120: red on the budget alone, which task/ci-budget splits per the owner's call.
- Main merged in (ci-budget, identity-followups, the inputs scenario's race fix, the datagram ceiling): conflicts in capi/src/settings.rs (imports: both the pump limits and the start failures), capi/src/state.rs (MORK_API_VERSION 16, one past main's 13 and the branch's 15, with main's doc; EVENTS_PER_PUMP stays gone for fit's content-set pump limits). PROTOCOL_VERSION stays main's 12: the branch left the wire alone.
- CI run 47959328503 on the merge 7a06b19: success, linux and windows; check 16 s of 60, nextest 376 passed in 66.4 s, the counted steps 80 s of their 105 s budget, the whole suite 118 s of the 120 s rob1 holds it to.
- Main merged in at 7a06b19 (MORK_API_VERSION 16); CI 47959328503 green: check 16 of 60 s, counted 80 of 105 s, whole suite 118 s. Merged to main as 210b31e, landing slice/fit.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

- [x] learning: a ScriptedClient that waits unpumped fills its event ring and its `last_server_tick` stops at the tick the ring filled at; a test that needs the current tick reads the server's (`ServerStats::last_tick`), not a client's. (L-IR7E26O44WORR6HL, edited)
- [x] decision: D-Y44D3GMEBBFV7MLS's refs gain core/src/net/server.rs#Inputs, where the input stream's "inputs only, refused at the tag" is now held alone. (D-Y44D3GMEBBFV7MLS, edited)
- [x] perf: no performance surface: test helpers and the input decode moved into core's Inputs::next, the wire and the tick's work unchanged (closing commit)

## Log
- 2026-12-08 initialized
- 2026-12-08 phase initialize → execute
- 2026-12-08 the four should-fixes done on task/input-stream-tidy, from merge/fit with main merged in
- 2026-12-08 review's should-fixes: the core type named `Input` and the server's words for it aligned; last_tick's doc covers a skipped period
- 2026-12-08 main merged in (task/ci-budget); MORK_API_VERSION 16
- 2026-12-08 phase execute → finalize
- 2026-12-08 harvested: L-IR7E26O44WORR6HL and D-Y44D3GMEBBFV7MLS edited
