---
created: 2026-12-11
---

# B-HK3OLOIETZ2RL25M Show an actor reaching past its body's voxel in a check shot

## Why
An actor's surface is lit by its body's voxel, so a fragment outside that voxel, an arm reaching into a darker one beside it, may read darker than the sim there. The check would fail it, but no shot of the check runs shows such a pose yet, so whether it happens is unknown.

## Notes
From task/check (U-FBJNSHRLHO5E46EF). A check viewpoint of an actor beside a light edge (a glowstick's pool, a cave mouth) would show it.
