---
status: accepted
date: 2026-12-10
read_if:
  - you change how the own actor is drawn in first person
  - you add an actor kind a player can be
refs:
  - core/src/actors/table.rs#pump
  - core/src/content/dolls.rs
---

# D-PHVFWONGEEIDBXX5 A kind that names nothing to hide from its eyes draws none of its own body in first person

## Context
Only the base doll names `first_person.hides`, the bones collapsed around the eye. Any other kind a player could be, a mob's, has no such list, so its whole body was drawn around the camera, which sits inside it.

## Decision
An own actor of a kind whose content names no first-person hides draws no part of its body from its eyes; seen from outside it is drawn whole as before.

## Why
The owner (first-person sheet, mob-kind-own = hide-own, 2026-12-10): a body drawn around the eye blocks the view; hiding it makes such a kind playable from its eyes at once, where a hides list per kind would be content work for every kind.

## Consequences
The test today is the figure's kind (a mob) rather than the list's emptiness, so a doll kind with an empty hides list would still be drawn whole; a kind that wants part of its body seen from its eyes names a hides list.
