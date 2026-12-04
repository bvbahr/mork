---
created: 2026-12-04
---

# B-MUUEVTDCI6YLCOR6 Reshape the world server to the sim thread, per-client queues and one frozen block

## Why
TODO: the need or problem, and who has it.

## Notes
perf. Before slice 6b, per D-NQZOY45L24TQMRQ7: the sim on its own thread at a fixed wall-clock tick with overruns counted; per-client input rings and outboxes in place of the peers lock, stats as atomics; subscriptions and want queues in the sim, every input ordered at tick boundaries by rotating slot and sequence; a fixed generation pool with per-client answer slots in place of spawn_blocking; one server block sized from new server-content capacities and frozen at start, joins refused when full. Probably a slice of its own; the counting-allocator test from the instruments task asserts the decision's four checks.
