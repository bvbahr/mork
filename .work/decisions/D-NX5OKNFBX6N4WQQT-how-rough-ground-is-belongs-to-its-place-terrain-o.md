---
status: accepted
importance: structural
date: 2026-12-23
read_if:
  - you set or change how rough, steep or bumpy natural ground is
  - you add a biome, a region or a road to the world, or change its generator
  - you say what ground a body or a vehicle has to manage
refs:
  - core/src/content/worldgen.rs#WorldgenContent
---

# D-NX5OKNFBX6N4WQQT How rough ground is belongs to its place: terrain of every kind may exist, and roads are made pleasant to drive

## Context
Facets at the roughness first tried throw a car about. The same hill was driven in three calmer versions (slice/faceted-ground's Evidence, U-4BNMJ2AID7YTGCND), and the sheet rough-ground asked the owner for one amount for all natural ground.

## Decision
The owner, 2026-12-23 (sheet rough-ground, rough), picking no option: "i think we should allow terrain to exist of all kinds / we should look into a more macro perspective in how maps are built/designed and in that respect as well consider roads (asphalt, dirt, gravel etc) where we'd design for the roads to be pleasant to drive on, whereas off-road would vary depending on "biome" or other macro factors".
- Natural ground has no one roughness. It follows from the place: its biome, or something else as large.
- Roads are designed to be pleasant to drive on, whatever ground they cross.

## Why
Our reading: one amount for the whole world trades the look of the hills against driving, everywhere at once. By place, rough country keeps its shapes, and a road is worth having.

## Consequences
- The roughest kind may exist, so whatever moves over ground has to hold on it. A car may fail there; a body may not stick, sink in or fall through.
- How a map is laid out is designed first (D-TE7AWNQDQ62GY3AB), and the faceted ground's generator is built to that.
- The sheet's figures say what each roughness does to a car. They are a scale to choose from, not limits. Only the calmest field rode at about the 0.30 g aimed for, so a road is at least as smooth as that.
- The default world stays gentle where one lives, with steep regions to find (D-EMEOATUI2UBTABFN).
- The owner's rule that asphalt eases into slopes (sheet ramps, 2026-12-15) belongs to how roads are shaped (D-JAL54OMCQ5UU347O).
