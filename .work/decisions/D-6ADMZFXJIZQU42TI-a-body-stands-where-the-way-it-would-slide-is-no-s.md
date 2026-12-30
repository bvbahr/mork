---
status: accepted
importance: structural
date: 2026-12-28
read_if:
  - you change what ground bears a body, or when it slides, jumps or is stopped by a slope
  - you change what a walk keeps of its speed along a steep face
refs:
  - core/src/movement/facets/step.rs#borne
  - core/src/movement/facets/step.rs#climb
  - core/src/movement/facets/step.rs#legs
---

# D-6ADMZFXJIZQU42TI A body stands where the way it would slide is no steeper than the limit, and a walk climbs no faster than that

## Context
Natural ground is walked up to 50 degrees, by players and zombies alike (D-BBQJOQ6UQIO44Q34). A box touches several facets at once, in gullies, on ridges and along walls, so "how steep is the ground here" has no one answer.

## Decision
- A body is borne where the way it would slide from rest is no steeper than the limit. This is one question, asked of the place and the ground alone. Standing, jumping and what far mobs are promoted onto all go by it.
- A walk gains no more height than the limit allows for its way, and over any stretch at most 1/8 m more.
- Steeper ground is a wall to who walks and a slide to who falls. A sliding body can't jump, and no speed is turned upward.
- On the ground a walk that is turned along a steep face keeps its speed. Off the ground the speed is turned with the body.

## Why
- Asked facet by facet, a gentle gully between two steep sides would bear nobody, though nothing in it slides. Asked of the way it would slide, a gully, a wedge and a groove along a wall need no rules of their own.
- With speed or the length of a tick in the question, standing and jumping could disagree at the same place.
- The way has to be measured, and the facets alone don't do it: a body can cross a narrow steep lip onto the next. Without the measure such lips were climbed at up to eight times the way along.
- The 1/8 m is there since a stretch can begin and end inside one of the small parts a walk is made of. Holding it tighter would mean carrying a measure from tick to tick in the state, the wire and the save, for a difference nobody sees.
- Each axis of a walk gains speed by itself. Cut to the face's line, it would never win back the walk's share, and a body pressed nearly head-on against a face all but stood.

## Consequences
- A narrow steep piece is crossed where what lies beside it makes up for it.
- A wall across a steep hillside makes a path along its upper side.
- The question is dear in a narrow gully between steep sides, where a body can stand still at the cap on a tick's work (B-PBPNAPI6NS5TVLIL).
- A walk that comes off the ground while it is turned can end a little over the limit (B-7K2AP6FQERLX5IBO).
