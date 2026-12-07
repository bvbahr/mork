---
created: 2026-12-07
priority: '2'
---

# B-RX4RYV6EPQ253CC6 Tidy task/input-stream after its review

## Why
TODO: the need or problem, and who has it.

## Notes
Fable review of f4b529d..1740857 (merged as 72421a5), should-fixes:
- pump_current (server/tests/world.rs:1203) can settle on a stale tick: one pump handles 64 events, eight players fill the 512-slot event ring in about 57 ticks and last_tick freezes; anchor on a tick read from the server after the wait, or pump until the tick stops advancing.
- stand_for duplicates pump_for (server/tests/allocation.rs:130-150); one helper taking a per-client action, as pump_doing does in server/tests/support/mod.rs.
- "inputs only" is held twice: Inputs::next (core/src/net/server.rs:316) yields only inputs, so carry_inputs' None arm (server/src/session.rs:155) is unreachable, and next repeats read_message's decode; keep one place.
- Nits: refused_as_a_breach's doc (server/tests/scenarios/inputs.rs:22) overstates what is checked; InputWriter::finish and reset in core/src/net/test_peers.rs discard their errors; pump_current's unwrap_or(0) against the file's expect style.
