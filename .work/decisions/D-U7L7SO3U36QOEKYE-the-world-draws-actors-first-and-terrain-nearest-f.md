---
status: accepted
date: 2026-12-10
read_if:
  - changing the world pass's draw order or terrain's depth test
  - carried lights or terrain cost too much GPU
refs:
  - client/src/window_main.c#draw_world
  - client/src/terrain.c#list_seen
---

# D-U7L7SO3U36QOEKYE The world draws actors first and terrain nearest first, so carried lights shade few hidden fragments Carried lights' per-fragment loop is the terrain shader's main cost, and overdraw ran it for fragments a nearer face hides. Drawing what is nearest first lets the depth test drop those fragments before the loop runs, with no extra pass and no change to the picture: actors go first, terrain's pages follow by ring of chunks around the camera, and terrain's strictly-less depth test keeps an actor the winner of a depth tie as when it was drawn last. Rings, not a sort: a per-frame comparison sort of the seen pages cost the frame thread more than the GPU saved in wide views. Testing each light against its lit box as well was tried and dropped: merged grids' boxes cover the view, so the test cost more than it saved. Owner-visible alternative not taken: a coarse copy past a distance, which changes the look.

## Context
TODO: the forces and constraints that made a decision necessary.

## Decision
TODO: one or two sentences of intent. Point at the code through `refs`; do not describe it.

## Why
TODO: why this option beat the alternatives, naming the alternatives.

## Consequences
TODO: what this makes easier, harder, or forbidden from now on.
