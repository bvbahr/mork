---
created: 2026-12-10
---

# B-7HLZBAHHXMOUANL6 Light shapes: add the cone and its range bound with night task 6

## Why
Items content holds only point lights (task/kit), so content cannot name a light the engine would ignore; the night DESIGN's cone for the torch waits for task 6, which draws it.

## Notes
From task/kit's harvest (U-IYXAFHTWF2HGBZOM). Add the variant to core/src/content/items.rs#LightShape with its range bound and refusals when task 6 starts.
