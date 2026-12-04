---
created: 2026-12-04
---

# B-3NBAIFL3WAMWLEHR Pump only live actors, not every kind times the whole capacity

## Why
TODO: the need or problem, and who has it.

## Notes
perf. The actor table's pump walks every kind across its whole capacity, so a sparse table costs as much as a full one; at 300 actors on rob1 the pump is 2.94 ms p99 against the 3 ms system limit (B-3FGUTOQCAHMLI2S6). Walk the live slots per kind.
- Terrain's crowd run on rob1 (300 actors): actors pump p99 3.52 ms, over the 3 ms system share.
