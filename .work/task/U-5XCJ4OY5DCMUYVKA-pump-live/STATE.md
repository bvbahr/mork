---
phase: execute
parent: U-BGHIMD6A7ESFRYR4
owner:
  - BR
  - claude
created: 2026-12-11
success_criteria:
  - The actor table's pump walks only live slots per kind, so its cost follows the crowd, not the capacity
  - A test shows the pump's result unchanged (same poses and palette) on a sparse and a full table
  - A build-host bench shows the pump's cost on a sparse large-capacity table falling; the reference machine's judged reading is left to a follow-up or done if the machine is free
  - Check and the suite pass; a perf Harvest line
---

# task/pump-live

## Purpose
The actors' pump is held to 3 ms of the main thread (D-CBCY4M2MH23FPM7A) and slice/limits found its worst frame bounding the actors' frame limit on the reference machine. Its walk over every kind across the whole capacity costs with the table's size, not the crowd's; walking only the live slots takes that term out.

## Scope
In: the actor table's live index and the pump's walk over it (core/src/actors/table.rs); a test that the rows are unchanged on sparse and full tables; a build-host bench of a sparse large table, before and after.
Out: the composer's own cost and why the client's pump costs more than the bench (B-3FGUTOQCAHMLI2S6); the reference machine's judged reading, which is busy with task/cull-judged's runs.

## Context & constraints
- Static allocation (D-PSG42SGCEEZ762OS): the live index is a slice of the table's block, sized from the capacity, measured by `Table::footprint` as the rest is.
- The rows stay as the walk wrote them: grouped by kind in content order, in slot order within a kind (D-JVZKFAZKHJMQBQBJ, L-DKE6PW55RUZ5O5UH).

### Origin
Promoted from backlog: B-3NBAIFL3WAMWLEHR Pump only live actors, not every kind times the whole capacity

### Why
The actors' pump is a main-thread system held to 3 ms (D-CBCY4M2MH23FPM7A); at 300 actors it reads 2.94 to 3.52 ms p99 on rob1, and walking every kind across the whole capacity costs with the table's size, not the crowd's.

### Notes
perf. The actor table's pump walks every kind across its whole capacity (core/src/actors/table.rs#pump), so a sparse table costs as much as a full one. Walk the live slots per kind.
- Terrain's crowd run on rob1 (300 actors): actors pump p99 3.52 ms, over the 3 ms system share.
- The walk is a slot check per kind, small beside composing, so it is unlikely to explain B-3FGUTOQCAHMLI2S6's threefold cost; measure both before folding them together.
- The 2.94 to 3.52 ms figures are wall time, taken before task/pump-cpu; re-read on thread CPU.


## Next
<!-- The cursor of the unit being worked: what is about to happen, and for a held unit the reason first.
     Rewrite it freely. A unit with open children keeps none: its present is its children. -->
Keep the live slots in the table, grouped by kind and in slot order, and walk them in the pump; the bench after.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 2: `a_pump_rows_every_live_actor_by_kind_in_slot_order_on_a_full_and_a_sparse_table` (core/tests/actor_table.rs) checks the rows against a walk over every slot, kind by kind, on a full table of 96, the same left sparse, its gaps spawned into, and full again: the rows' actors and kind ranges, each pose bit for bit the composer's of its input, place, wielded item and light. It passes on the walk it replaces.
- Criterion 3, before (build host, unjudged; `pump_cost`, thread CPU, 2000 pumps, five runs): 32 actors in a table of 32, p50 51.1 to 51.2 us; spread over a table of 1024, p50 53.2 to 53.3 us, so the walk over the capacity adds about 2.1 us at 1024 slots. /scratch/agent1/mork/U-5XCJ4OY5DCMUYVKA/bench-before.txt

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
