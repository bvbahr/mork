---
status: accepted
importance: structural
date: 2026-12-23
read_if:
  - you change what a terrain quad's words hold
  - you give the terrain a new shape, such as stair pieces
refs:
  - core/src/world/mesh.rs#Field
  - core/src/world/slope/reach.rs#NORMAL_RING
---

# D-BS55ZLRSLFWP4UP5 A slope's corner rises are packed in words the terrain's quad already had

## Context
Sloped ground needs four corner rises a quad, and the quad's three words were full. Terrain is close to its GPU share, and arithmetic in its vertex stage costs every quad (L-2G656AQKKVCIR4PQ).

## Decision
The rises take the place of the quad's size and wide corner, which said nothing any more: every quad is one cell, so its size is its level's. One field of the quad is a tagged union (a face, a ladder or a slope) and is read only through one answer.

The quad has four words since the new ground (d8aeb9d69): facets, and the slants of buildings, need the fourth. The slopes this record is about leave it 0. An upload is sized by four words for every quad (`core/src/world/mesh.rs#Quad`).

## Why
A buffer of rises a chunk would have cost a slot and an upload path, and a finer split would have multiplied the quads. Three words kept the stride, the page's bytes and every upload as they were then.

## Consequences
- Bits are left in the field for stair pieces. A quad is sloped or a stair piece, never both.
- A normal smoothed over the ground around had no room in three words. The ring of one cell the mesh job keeps is for that.
- A top whose rises are all 0 is still sloped in form, so whether a chunk holds a slope is asked of the rises.
