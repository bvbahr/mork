---
created: 2026-12-31
---

# B-F73WBXVRRIEVSQW2 Two picture runs of one place may show different trees, probably for a chunk that had not come yet

## Why
Two picture runs of one place on one build may show different trees and ground. In the light's trial's place `wood-s4` (`tools/light/zombies-places.json` on `trial/light`), evening and night, some trees stood in one run and not in the other, in the same box of the picture, with every word of the light off as well. Up to 21 steps of 255 apart. Three noon cameras differed likewise from pictures kept some hours before (`wood-s0`, `wood-s4`, `wall-fiy0`). For some such pictures the check says "a pixel in a chunk not held", so it is probably a chunk still on its way when the picture is taken, on a loaded host. That is not proven. If it weren't so, worldgen would differ between runs, which D-276Z5EFVMZJ73CIW forbids.

## Done-when
- It is known whether a chunk was missing or the world differed
- A picture run waits for every chunk in its view, or fails and says which one is missing

## Notes
- A street at noon lacked its farthest chunk in one run too (task/air-and-sun, step 5).
- Seen 2026-12-31 in software on gpc21 at a load of 40 to 60.
