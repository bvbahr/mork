---
date: 2026-12-10
read_if:
  - you add per-fragment work or varyings to terrain's shader
refs:
  - client/src/sky.c
---

# L-Q3SNOLQFDSZW5XB5 A vector varying through terrain's fragment stage cost about 0.5 ms on rob1; a scalar did not

## Observation
On rob1's Radeon, carrying a vector through terrain's fragment stage cost about 0.5 ms at terrain's p99 where a scalar did not. Laying a hue on the encoded colour instead draws the same: a power scales a product factor by factor, so the tint can be applied after the gamma step as one multiply. From task/day (U-5RFBKF3TATFB4GUA).

## Why it matters
Terrain's share is 7 ms and it sits near 6.6; a per-fragment varying is not free there. Prefer a scalar varying and frame-invariant work outside the shader.
