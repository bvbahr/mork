---
date: 2026-12-10
read_if:
  - you pick or tune the picture's light curve
  - a light's pool reads blocky or cut out of black
refs:
  - client/src/sky.h#SKY_GLSL
  - content/local/view.libsonnet
---

# L-RJ3XMHKN6IFQEDKE A light curve's largest on-screen step can be its last, from the lowest lit level to black

## Observation
Under the old picture curve (a falloff per level and a floor for any lit level), a glowstick's last lit voxel drew at 0.24 of full brightness encoded and the next at black: about seven times the average step across the pool (0.035). The owner read the pool as janky blocks cut out of black (task/night-tune).

## Why it matters
A curve that looks gentle in its falloff can still put its largest on-screen step at level 0. When picking or tuning a light curve, judge the step from the lowest lit level to black alongside the falloff.
