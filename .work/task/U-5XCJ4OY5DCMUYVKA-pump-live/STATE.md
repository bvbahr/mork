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
Review, then finalize: the lead records the Harvest on main. The reference machine's judged reading waits for it to be free (task/cull-judged holds it).

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1: the table keeps its live slots in a slice of its block sized by the capacity (`Table::live`, measured by `Table::footprint` as the rest is), in row order, kind then slot (core/src/actors/table.rs#live_order); a spawn and a despawn place and take the slot by a binary search and shift the list, and the pump walks the live slots once to advance them and once to compose them, each kind's a run of the list. Nothing in a pump walks the capacity.
- Criterion 2: `a_pump_rows_every_live_actor_by_kind_in_slot_order_on_a_full_and_a_sparse_table` (core/tests/actor_table.rs) checks the rows against a walk over every slot, kind by kind, on a full table of 96, the same left sparse, its gaps spawned into, and full again: the rows' actors and kind ranges, each pose bit for bit the composer's of its input, place, wielded item and light. It passed on the walk it replaces and passes on the live walk; `first_person` and the rest of actor_table pass unchanged.
- Criterion 3 (build host, under its usual load, unjudged; `pump_cost`, thread CPU, 2000 pumps, five runs each). Before: 32 actors in a table of 32, p50 51.1 to 51.2 us; spread over a table of 1024, p50 53.2 to 53.3 us, so the walk over the capacity added about 2.1 us at 1024 slots. After: 51.3 to 52.0 us in a table of 32, 51.5 to 51.9 us in one of 1024: the table's size no longer shows. /scratch/agent1/mork/U-5XCJ4OY5DCMUYVKA/bench-before.txt, bench-after.txt. The reference machine's reading is not taken: it is busy with task/cull-judged's judged runs.
- Criterion 4, on the build host: `env -u MORK_OUT mise run check` exit 0 (44 s of its 60 s budget), `mise run test` exit 0 (nextest 853 passed, 8 skipped; unit-test 1461 checks and ui-test 572, none failed; 101 s of its 151 s, unjudged as unmeasured), `dev-proc check` ok. The perf line is in Harvest.
- What the bench says about slice/limits' finding: the walk was about 2 us of a pump at 1024 slots, and the client sizes its table to its crowd and remotes (client/src/window_main.c), so the trials' tables were near full and the walk there cost the kinds' passes over a full table, microseconds beside actors-pump's 3.3 to 4.9 ms worst frames. This change does not explain or remove those.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [ ] perf: done: the pump walks the live slots, not the capacity; on the build host the table's size term (about 2.1 us p50 at 1024 slots for 32 actors) is gone, the crowd's cost unchanged. A spawn and a despawn now shift the live list, at most the capacity's u32s, off the pump. Not done: the reference machine's judged reading of actors-pump, as the machine is busy with task/cull-judged. Gap: actors-pump's worst frame on the reference machine (3.3 to 4.9 ms at 192 to 256 actors, against 3 ms) stands, as the walk was microseconds of it; it is B-3FGUTOQCAHMLI2S6's question and slice/limits' backlog line, not this task's.
- [ ] backlog (perf): re-read actors-pump on the reference machine at the actors trial's 192 and 256 rungs after task/pump-live, on thread CPU, once task/cull-judged frees it; expect no change beyond the noise, which would confirm the worst frame lies in composing (B-3FGUTOQCAHMLI2S6) or outside the pump's own work.
- [ ] learning: the actor pump's walk over its capacity is microseconds (about 2 us for 1024 slots and the base kinds on the build host) and the client's table is sized to its crowd, so the walk never explained actors-pump's milliseconds; read: when actors-pump goes over its share.
- [ ] decision: the actor table keeps its live slots in row order (kind, then slot) in one capacity-sized list that a spawn and a despawn shift, so the pump walks only the live and its rows stay as the walk over every slot wrote them; chosen over per-kind lists (a list per kind each the capacity long, or linked lists in spawn order, which reorder rows) and over a counting sort each pump (a second pass and a second list); refs core/src/actors/table.rs#live_order.

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 the rows' test and the bench committed and read on the walk over every slot; the live walk in their place
