---
created: 2026-12-08
---

# B-FJ3OAWGDSWTJT5DB Content fields name their unit

## Why
Content fields carry their unit (_m, _ms, _s, _px, _kib, _voxels, _ticks) except movement and habitus, spawn_x and spawn_z beside spawn_spacing_voxels, and remote_blend_per_second beside stream_kbit_per_s; MAX_SPEED_METRES and MAX_ACCELERATION_METRES label m/s and m/s2 as metres. A modder reads the unit from the name, and a wrong unit is a wrong world.

## Notes
From the overarching review of 2026-12-08 (part 3, smaller naming items). Ready: habitus has moved these fields; spawn_x and remote_blend_per_second are still unit-less.
