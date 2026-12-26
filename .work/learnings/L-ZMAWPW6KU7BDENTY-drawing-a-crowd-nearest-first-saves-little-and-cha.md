---
date: 2026-12-26
read_if:
  - sorting actors to cut their overdraw
  - changing the order in which actors are drawn while the picture has to stay as it is
refs:
  - client/src/actors_render.c
---

# L-ZMAWPW6KU7BDENTY Drawing a crowd nearest first saves little and changes the pixels where two bodies meet at equal depth

## Observation
Drawing the crowd nearest first saved about 0.19 ms of its 4.7 on the reference machine, less than half of what overdraw had been measured to cost. It also changed 1 to 5 single pixels in 148 to 201 of some 900 frames, each time where two bodies meet at equal depth: the depth test lets the last one drawn win, so another order is another picture.

## Why it matters
An order is part of the picture as long as equal depths pass. A change that has to leave every pixel as it was cannot sort the actors, and one that may touch the picture has this saving still to take.
