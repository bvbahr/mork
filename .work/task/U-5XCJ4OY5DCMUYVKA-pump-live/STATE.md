---
phase: finalize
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
The actors' pump is held to 3 ms of the main thread (D-CBCY4M2MH23FPM7A) and slice/limits found its worst frame bounding the actors' frame limit on the reference machine. Its walk over every kind across the whole capacity costs with the table's size, not the crowd's; the unit measures that term and takes it out if it pays.

## Scope
In: a test that holds the pump's rows on sparse and full tables; a build-host bench of one crowd in a table of its size and in a large one; the live walk, if the bench shows it pays.
Out: the composer's own cost and why the client's pump costs more than the bench (B-3FGUTOQCAHMLI2S6); the reference machine's judged reading, which is busy with task/cull-judged's runs.
Re-scoped after review: the live walk was built, measured and dropped (criterion 1 rejected); the test, the bench and the learning land.

## Context & constraints
- Static allocation (D-PSG42SGCEEZ762OS): any live index is a slice of the table's block, sized from the capacity.
- The rows stay as the walk writes them: grouped by kind in content order, in slot order within a kind (D-JVZKFAZKHJMQBQBJ, L-DKE6PW55RUZ5O5UH).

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
Review, then finalize: the lead closes criterion 1 as measured and rejected and records the learning on main.

## Evidence
<!-- Proof against success_criteria: test runs, commits, measurements. -->
- Criterion 1, measured and rejected: a live list (the live slots in a capacity-sized slice in row order, shifted by spawn and despawn) was built and passed criterion 2's test, and took the table's size out of the bench (below). It is not kept: the walk it removes is about 2.1 us of a pump at 1024 slots, and the client sizes its table to its crowd and remotes (client/src/window_main.c), so its tables are near full and the gain is nil where it matters, while the list is a second index kept in step with the slots, an order resting on a kind never changing, and a shift on every spawn and despawn (review out.md, M1). The pump keeps its walk over every slot.
- Criterion 2: `a_pump_rows_every_live_actor_by_kind_in_slot_order_on_a_full_and_a_sparse_table` (core/tests/actor_table.rs) checks the rows against a walk over every slot, kind by kind, on a full table of 96, the same left sparse, its gaps spawned into, and full again: the rows' actors and kind ranges, each pose bit for bit the composer's of its input, place, wielded item and light. It passes on the walk, and passed on the live list while it stood.
- Criterion 3 (build host, under its usual load, unjudged; `pump_cost`, thread CPU, 2000 pumps). On the walk: 32 actors in a table of 32, p50 51.1 to 51.4 us; spread over a table of 1024, p50 53.1 to 53.3 us (eight runs over two readings), so the walk over the capacity adds about 2 us at 1024 slots. On the live list: 51.3 to 52.0 us and 51.5 to 51.9 us (five runs): the size term gone, the dense case no better. /scratch/agent1/mork/U-5XCJ4OY5DCMUYVKA/bench-before.txt, bench-after.txt. The reference machine's reading is not taken: it is busy with task/cull-judged's runs, and with the walk unchanged there is nothing of this unit's to judge there.
- Criterion 4, on the build host, at the re-scoped tip: `dev-proc check` ok; `env -u MORK_OUT mise run check` exit 0 (24 s of its 60 s budget); `mise run test` exit 0 (nextest 853 passed, 8 skipped; unit-test 1461 checks and ui-test 569 and 572, none failed; 91 s of its 151 s, unjudged as unmeasured). The perf line is in Harvest.
- What the bench says about slice/limits' finding: the walk is microseconds beside actors-pump's 3.3 to 4.9 ms worst frames on full tables; it neither explains nor bounds them.

## Harvest
<!-- Candidates found along the way. Finalize promotes or drops every unchecked item:
     - [ ] decision: …   → record decision
     - [ ] learning: …   → record learning
     - [ ] backlog: …    → record backlog
     - [ ] process: …    → retrospective (change the process, or drop it)
-->
- [x] perf (in the closing commit): the pump's walk over every slot was measured on the build host (`pump_cost`): about 2.1 us p50 at 1024 slots for 32 actors. Not changed: the client sizes its table to its crowd, so the walk is a few passes over a full table, microseconds of a 3 ms share, and a live list would cost a second index for no gain there. Not done: a reading on the reference machine, which was busy and has nothing of this unit's to judge. Gap: actors-pump's worst frame there (3.3 to 4.9 ms at 192 to 256 actors, against 3 ms) stands; it is B-3FGUTOQCAHMLI2S6's question (noted there) and slice/limits' backlog line.
- [x] learning (L-3BRX7IV4VTFUCQIC): the actor pump's walk over its capacity is microseconds (about 2 us for 1024 slots and the base kinds on the build host) and the client's table is sized to its crowd, so the walk never explained actors-pump's milliseconds; read: when actors-pump goes over its share, or a live list for the actor table is proposed; refs core/tests/actor_table.rs#pump_cost.

## Log
- 2026-12-11 initialized
- 2026-12-11 phase initialize → execute
- 2026-12-11 the rows' test and the bench committed and read on the walk over every slot; the live walk in their place
- 2026-12-11 review (pi, M1/M2): the live list dropped, criterion 1 measured and rejected; the test, the bench and the learning stay; the re-read noted on B-3FGUTOQCAHMLI2S6
- 2026-12-11 merged to main (branch CI 48825900448, its check rerun after a cold-fetch overrun; check and the suite at the merge, 106 s of 151); criterion 1 closed as measured and rejected
- 2026-12-11 phase execute → finalize
