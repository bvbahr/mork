---
created: 2026-12-13
---

# B-2UCBQM7BGHF5YQMI Visible impact of carried light pooled through a one-voxel roof or wall at coarse distance

## Why
Roof-glow (U-E3DHYCF5QEE4IMLJ) stopped static block light leaking through a one-voxel barrier on coarse faces. Carried light (a player's glowstick or flashlight) is still pooled over the whole coarse cell, so a carrier standing just behind such a roof or wall may light its far side when seen from a distance. Whether anyone would notice is unknown.

## Done-when
- A shot from afar of a carrier behind a one-voxel wall or roof shows whether the far side lights up; if it does, it is fixed or the owner accepts it.

## Notes
- Pooling confirmed at core/src/world/light.rs#pool and client/src/terrain.c#carried_light.
- Ruling (2026-12-15, shoot-first, sheet drive-calls/2026-12-15-horde-and-backlog.ask.json): when it comes up in play, show the owner a distant screenshot; the owner judges before any fix.
