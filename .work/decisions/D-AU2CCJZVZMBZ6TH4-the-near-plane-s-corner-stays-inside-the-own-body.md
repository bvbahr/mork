---
status: accepted
date: 2026-12-10
read_if:
  - changing the view's fov or near plane, the first-person body, or adding a doll to be seen from its eyes
refs:
  - core/src/content/view.rs#FIRST_PERSON_CLEARANCE_METRES
  - core/src/content/view.rs#near_corner_metres
  - core/tests/first_person.rs
---

# D-AU2CCJZVZMBZ6TH4 The near plane's corner stays inside the own body's first-person clearance, checked at view content's load

## Context
From its eyes, the own player sees its own body below the eye, its head and neck collapsed (task/first-person). The near plane cuts whatever lies nearer the eye than its corner radius, which depends on content's near, fov and the render's aspect.

## Decision
View content may not ask for a near plane whose corner lies farther from the eye than the first-person clearance, the distance the sweep test proves the base doll's visible faces keep from the eye over the pitch range, the gaits, the jump and the strikes at every pitch, a strike's upward aim being capped by the doll's content (`action.aim.up_limit_degrees`; owner, first-person sheet, cap-aim, 2026-12-10). The base view's near plane is lowered to fit within it.

## Why
A body cut open below the eye is what the collapse and the anchor exist to prevent. Content can set fov and near past what the sweep proves, so the bound is held where content is read, for every set and mod, not only in a test.

## Consequences
A wider fov needs a nearer near plane. A mod doll's own clearance is not proven at load: the constant is the base doll's, and its margin over the sweep's minimum is thin, so a doll change that brings a face nearer fails the sweep.
