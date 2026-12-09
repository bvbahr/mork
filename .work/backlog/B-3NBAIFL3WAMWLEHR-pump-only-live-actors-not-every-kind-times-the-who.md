---
created: 2026-12-04
---

# B-3NBAIFL3WAMWLEHR Pump only live actors, not every kind times the whole capacity

## Why
The actors' pump is a main-thread system held to 3 ms (D-CBCY4M2MH23FPM7A); at 300 actors it reads 2.94 to 3.52 ms p99 on rob1, and walking every kind across the whole capacity costs with the table's size, not the crowd's.

## Notes
perf. The actor table's pump walks every kind across its whole capacity (core/src/actors/table.rs#pump), so a sparse table costs as much as a full one. Walk the live slots per kind.
- Terrain's crowd run on rob1 (300 actors): actors pump p99 3.52 ms, over the 3 ms system share.
- The walk is a slot check per kind, small beside composing, so it is unlikely to explain B-3FGUTOQCAHMLI2S6's threefold cost; measure both before folding them together.
- The 2.94 to 3.52 ms figures are wall time, taken before task/pump-cpu; re-read on thread CPU.
