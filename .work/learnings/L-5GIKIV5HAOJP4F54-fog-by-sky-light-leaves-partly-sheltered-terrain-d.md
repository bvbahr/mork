---
date: 2026-12-11
read_if:
  - you change fog, the view distance or the far terrain's look
refs:
  - client/src/sky.h#SKY_GLSL
  - core/src/content/view.rs#FogContent
---

# L-5GIKIV5HAOJP4F54 Fog by sky light leaves partly sheltered terrain darker than the sky at the fog's end

## Observation
With fog fading toward the sky by the place's sky light (D-UHPLHWSKSBGO7K5L), the standing frame run's horizon shot at the shipped fog differs from main's in 930 pixels, where two runs of main differ in 1: slivers of terrain the sky only partly reaches, at the fog's far end, are drawn a few levels darker than the sky they melted into before (task/cave-fog; drive-calls/2026-12-11-cave-fog/at-merge/horizon-before.png, -after.png, -changed.png).

Resolved: over the fog's last stretch the colour now turns to the sky's where sky light reaches, continuously down to no turn where none reaches (D-UHPLHWSKSBGO7K5L; task/fog-soften, U-E3FTVRSC4XTMNAUQ), and the slivers are the sky's colour again in that horizon shot (drive-calls/2026-12-11-fog-soften).

## Why it matters
Fog's end is where the view's terrain ends, so anything that does not reach the sky's colour there outlines that edge. A change to fog, the view distance or the far terrain's look is to be checked against the horizon shot at the shipped fog, not only at an evidence fog pulled in close.
