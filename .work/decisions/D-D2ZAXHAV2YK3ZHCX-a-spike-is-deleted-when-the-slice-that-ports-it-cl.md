---
status: accepted
date: 2026-12-04
read_if:
  - you add, port or delete a spike
  - you look for reference code under spike/
refs:
---

# D-D2ZAXHAV2YK3ZHCX A spike is deleted when the slice that ports it closes

## Context
spike/ holds 428 tracked files that look like the real thing and break the pillars by design, and agents copy what they find. git keeps them after deletion.

## Decision
Each spike is deleted in the commit that closes the slice porting it (owner, 2026-12-04). A spike whose answer is already ported is deleted now. A record that needs a spike's code points at it by commit rather than by path.

## Why
Code that breaks the pillars by design, left beside the real code, is copied as if it were the real code. History keeps every spike reachable for whoever needs it.

## Consequences
spike/stack goes now; spike/workers goes once its records point at the core or a commit; spike/chunk-light goes with the terrain slice; spike/actors goes with the composer slice; spike/ui goes with the UI host slice.
