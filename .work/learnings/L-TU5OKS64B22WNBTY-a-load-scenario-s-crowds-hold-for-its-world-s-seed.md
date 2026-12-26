---
date: 2026-12-26
read_if:
  - you change the load scenario's seed, its land or where its crowds stand
refs:
  - server/tests/support/world.rs#raise_sites
  - server/tests/support/world.rs#raise_horde
---

# L-TU5OKS64B22WNBTY A load scenario's crowds hold for its world's seed and for the spot they were placed at

## Observation
The load scenario's crowds are placed by the land of one seed. The base set's own seed puts the four sites of the 512 up to 135 m above and 62 m below each other, and a seed that suits one phase's bounds has broken another's placement. Hunters are raised at one a tick, and the scripted players jump and drift meanwhile, tens of metres downhill by the time some hundreds stand.

## Why it matters
- A change of seed, or of the land under it, moves every phase: run them all, and not the one it was made for.
- A placement is judged at the spot it was made for, and asks for some player near it, never for all of them.
