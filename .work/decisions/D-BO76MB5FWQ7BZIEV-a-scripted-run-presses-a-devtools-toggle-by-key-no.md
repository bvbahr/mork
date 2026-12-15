---
status: accepted
date: 2026-12-15
read_if:
  - scripting a window UI scenario's steps, or giving --ui-clicks a new verb
refs:
  - client/src/ui_window.c
  - client/src/launch.c
---

# D-BO76MB5FWQ7BZIEV A scripted run presses a devtools toggle by key, not by click

## Context
The window UI scenario drives screens with scripted steps (`--ui-clicks`). A click names a button by its verb, and the slice's DESIGN.md had the tools' toggles carry their tool as an argument to the click.

## Decision
A scripted run presses a tool's toggle by key (`key:devtools`, `key:down`, `key:space`, a tool's own key), not by click: the scripted clicks leave a tool's controls out, and `--ui-clicks` refuses the verb `tool`.

## Why
- The tools' toggles share the verb `tool`, so a click by verb cannot tell them apart without an argument the clicks do not carry.
- The panel is keyboard-first (the owner); keys are what a player uses and what the scenario must prove works.

## Consequences
A control that shares its verb with others is reached by key in a scenario; a new tool adds no new verb to the scripted clicks.
