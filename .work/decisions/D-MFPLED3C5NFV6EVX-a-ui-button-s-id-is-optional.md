---
status: accepted
date: 2026-12-08
read_if:
  - writing UI content or changing the UI types
refs:
  - client/src/ui_tree.c
  - content/ui/types.luau
---

# D-MFPLED3C5NFV6EVX A UI button's id is optional

## Context
The UI types required a button's `id` while the host accepted a button without one, so the types and the host disagreed (the first overarching review's G9).

## Decision
A UI button needs no `id`; the host names an id-less button by its path, as it does a window.

## Why
The host already accepted id-less buttons, and a window's id was already optional; the types now say what the host does, so luau-analyze and the host agree.

## Consequences
A mod that never reacts to a button can leave its id out. A mod that reacts to one names it, since a path changes when the tree around it does.
