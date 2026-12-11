---
status: accepted
date: 2026-12-10
read_if:
  - changing the world pass's draw order or terrain's depth test
  - carried lights or terrain cost too much GPU
refs:
  - client/src/window_main.c#draw_world
  - client/src/terrain_cull.c#terrain_cull_list
---

# D-U7L7SO3U36QOEKYE The world draws actors first and terrain nearest first, so carried lights shade few hidden fragments

## Context
Seven carried lights in view put terrain and the GPU over their budgets on the reference machine. The carried-light loop is the terrain shader's main cost, and overdraw ran it for fragments a nearer face hides.

## Decision
Actors are drawn before terrain, terrain's pages follow by ring of chunks around the camera, nearest first, and terrain's depth test is strictly nearer, so an actor still wins a depth tie as when it was drawn last.

## Why
Nearest-first lets the depth test drop hidden fragments before the loop runs, with no extra pass and no change to the picture. Rings, not a sort: a per-frame comparison sort of the seen pages cost the frame thread more than the GPU saved in wide views (L-YI4MHUBTJH6IPEKV). Testing each light against its lit box was tried and dropped (L-ABW7MWOMT4JOWVFK). A coarse copy past a distance would also cut the cost but changes the look, so it was left to the owner and not needed.

## Consequences
A new opaque draw in the world pass goes before terrain, or loses this saving for what it covers. Pages beyond the last ring keep no order among themselves; that costs only overdraw far out, where fog fades the picture.
