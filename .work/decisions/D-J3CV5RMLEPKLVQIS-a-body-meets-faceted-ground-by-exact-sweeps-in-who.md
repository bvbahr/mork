---
status: accepted
importance: structural
date: 2026-12-28
read_if:
  - you change how a body, a ray or a tool finds out what of the faceted ground is in its way
  - you want to add a skin, a tolerance or a floating-point sum to the facet step
refs:
  - core/src/movement/facets/mod.rs#METRE
  - core/src/movement/facets/sweep.rs#Face
  - core/src/movement/facets/reach.rs#walks_on_facets
---

# D-J3CV5RMLEPKLVQIS A body meets faceted ground by exact sweeps in whole numbers, one axis at a time, without a skin

## Context
Natural ground is a depth field with slanted facets, and what is dug or built stays on the half-metre grid (D-BBQJOQ6UQIO44Q34). A player's box has to go through one-block gaps and low tunnels in it at any speed, and the client has to reach the same place as the server. The older ground of whole blocks keeps a small skin round a body, since its sums are in floating point.

## Decision
- A body stays an upright box. It moves by sweeps, one axis at a time, and each sweep ends at the farthest whole distance whose entered space is clear.
- Places, lengths and depths in a step are whole numbers, on a grid of 2⁻²⁰ m. There is no skin and no tolerance: touching isn't overlapping.
- A sweep tells what it met. Natural ground met through what was dug away in front of it is told as a cut, and not as a facet. Ground that wasn't gathered or isn't held is a thing of its own that stops the body.

## Why
- A box that was clear before a sweep is clear after it, whatever its speed. So nothing passes through a thin sliver or sinks in, and no test has to find the speed at which it would.
- The depth is linear within each part of a cell, so it is greatest at a point made of the box's own bounds. That is why the overlap can be exact in whole numbers.
- Sampling points of the box is cheaper, but it passes slivers and edges. A sweep along the slant, or a general solver for convex shapes, needs divisions and tolerances, and tolerances are what makes a body stick or sink.
- In floating point the same sum in another order can land on the other side of an edge (L-6FAJBNIF3TNMU2FA). Doubles only make that rarer. Whole numbers end it, and client and server agree.
- A cut has the side of a block, so stepping has to know it from a slope. And a caller that can't tell "nothing there" from "not known" would let a body walk into ground that hasn't come yet.

## Consequences
- A gap as wide as the body lets it through.
- Speeds stay in floating point on the wire and in content, and are rounded to the grid each tick. A kind that would move less than a unit along the larger axis at some heading is refused at load.
- Whatever else asks if a body is clear of this ground goes through the same sweeps or the same overlap test.
