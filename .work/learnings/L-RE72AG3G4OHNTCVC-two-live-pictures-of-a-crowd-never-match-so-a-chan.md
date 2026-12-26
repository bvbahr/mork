---
date: 2026-12-26
read_if:
  - proving that a change to the drawing leaves the picture as it was
  - comparing pictures of two builds with actors in them
refs:
  - client/src/actors_scene.c
---

# L-RE72AG3G4OHNTCVC Two live pictures of a crowd never match, so a change is judged by drawing one state both ways

## Observation
Two live pictures of a scene with actors never matched pixel for pixel while the lit crowd's shadows were worked on, nor did two of one build in one mode. What did tell a change apart was drawing each frame both ways from one state in one run: 949 frames where nothing should change had no differing pixel, and with a wrong skip put in on purpose every one of them differed.

## Why it matters
A difference between two builds' pictures proves nothing without a control pair of one build beside it, and no difference proves nothing until a fault put in on purpose has been seen. Drawing one state both ways gives both answers at once.
