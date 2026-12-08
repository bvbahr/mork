---
created: 2026-12-04
---

# B-RETNLXFQNLMZ63M3 Give the crowd run its own camera again

## Why
The horde's actor budget (4 ms, D-CBCY4M2MH23FPM7A) was measured with the crowd framed; crowd.sh now flies the terrain viewpoints, so its actor figure no longer compares with that baseline and a crowd regression can hide.

## Notes
perf. crowd.sh now flies the terrain viewpoints, so its gpu-actors figure no longer frames the 300 actors the horde budget was measured on. An orbit viewpoint in a content variant would restore the comparison.
- Overarching review 4 (F8): the crowd run names its kinds (mobs only for the horde baseline), so a player-model change cannot move the horde's instrument.
- Overarching review 5: ci-shots gave world.actor_kind, one kind or all (core/src/content/client.rs#ClientWorldContent). The horde baseline needs a set of kinds, or a crowd content set per mob kind; with the orbit viewpoint that makes the crowd run a content set like doll-close, count included, and scripts/crowd.sh's --actors and its 'the horde the actor budget is set for' comment go.
