---
date: 2026-12-26
read_if:
  - you change what an actor's shader reads for its light, or a scene of the light check
refs:
  - content/sets/glow-beam.content.ts
  - core/src/replica/check.rs
---

# L-6UTANQP6PDVP2ZD7 A light check proves only the mix-ups its scene can show; a half-hidden body tells one limb from another

## Observation
A light check that compares what an actor's shader drew with what the core worked out passed though the shader read the wrong limb: every body in the scene stood in the open or wholly behind a wall, so each of its limbs had the same answer. Only a body cut in half by an edge, dark legs and a lit trunk, told one limb from another. Before that, the check had left out every pixel of an actor for a different reason, and nothing said how many pixels it had judged.

## Why it matters
A comparison proves only the differences its scene holds. A scene meant to catch a mix-up needs a place where the right and the wrong source give different answers, and the fault put in on purpose has to fail on just that place, more than once, since an animation can move the limb off the edge.
