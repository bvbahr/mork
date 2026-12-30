---
date: 2026-12-29
read_if:
  - two draws or two chunks have to meet at the same corner in the picture
  - you change how a vertex shader works out a position
refs:
  - client/src/terrain.c
  - tools/harness/tests/checkout/terrain_corners.rs
---

# L-4LKTGRQ2O4SOC6AS Equal corners are not equal positions unless the shader's sum is precise

## Observation
On the new ground two chunks hold the same corner exactly, each as its own offset plus a whole number of 128ths of a metre. The terrain's vertex shader adds the two and takes the eye away. As written, that sum is the same to the bit from both sides. A GLSL compiler may add in another order, and Mesa did: the two sides then lay up to 8 millionths of a metre apart, and a pixel whose centre fell between them showed the clear. In 64 views of open ground at 5120 by 2880 there were 24 such pixels with the software driver and 17 on the reference machine (Radeon, Mesa 25.0.7), and none on either with `precise`. The hole is one pixel at any size of picture, so it does not grow at twice the target.

## Why it matters
- Where two draws have to meet, equal numbers in the buffers are not enough. The drawn position has to be `precise`, and so does every variable on the way to it, in every program that draws the same corners.
- `precise` is in core GLSL since 4.00, and it cost nothing that could be measured on the reference machine.
- It says nothing about an edge that only one side splits. That is the mesher's to mend: a corner that lies on the edge of a neighbour's face has to be a corner of that face too.
