---
created: 2026-12-09
---

# B-TOGTQ46R3PBUGNPZ Nothing guards the order of the full digest's feeds in habitus.rs

## Why
Nothing covers the order of the full digest's feeds in content/habitus.rs (HabitusContent::feed_tunable, outside every source digest): swapping two feeds lets two builds with swapped values agree on `full`.

## Notes
- From task/schema-identity; it predates it, as the old STRUCTURAL_SCHEMA counter did not cover it either.
