---
created: 2026-12-11
---

# B-NWSQU4XXODI3LUZZ A breach's value prints in floating notation past a million

## Why
A breach of a span read in microseconds says `5.16342e+06 us over its 5000000 us` (the join's and the first frame's): `number` in tools/harness reads poorly past a million, so the figure an owner reads is harder than it needs to be (task/first-frame).

## Notes
Two tests pin today's form: main.rs's test of `number`, and scenarios/mod.rs's first-frame breach.
