---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - changing the fly mode's step or what reads an actor's grounded flag
refs:
  - core/src/movement.rs#step
  - core/src/movement.rs#a_flier_rises_hangs_and_sinks_at_its_climb_speed_and_keeps_its_mode
---

# D-LXITY4FRZ3FZWPD2 A flier is never grounded; grounded is a walker's alone

## Context
task/devtools-tracer added `fly` to the shared step. A walker is grounded when it stops falling onto a floor; a flier resting on a floor, or sinking onto one with the descend key, would meet the same test.

## Decision
A flier is never grounded: `grounded` is a walker's alone.

## Why
- A flier on a floor would flip its flag with every press of the descend key, and the step lag and the doll's pose both read the flag; one rule keeps them reading a flier one way.
- A flier does not step up ledges, and its jump key climbs at any height, so nothing it does reads the flag.

## Consequences
- Landing is a mode change back to walking, not a flag; the step lag takes a flight and its landing's coast for no teleport.
- A fly-through actor (`fly_through`, task/devtools-noclip) is a flier here too, never grounded, so nothing that reads the flag needs to know that mode.
