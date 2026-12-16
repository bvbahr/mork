---
status: accepted
date: 2026-12-15
read_if:
  - you change how far a mob sees at a given light
  - you change the picture's light curve or add a night-sighted kind
refs:
  - core/src/content/actors/kinds.rs#SightRanges
  - core/src/content/actors/kinds.rs#LIGHT_LEVELS
  - core/src/content/actors.rs#SightContent
---

# D-QVO4KW3A7CC7GG3Z Sight range shrinks linearly with the light level from the seen threshold

## Context
A single sight range whatever the light only switches sight off at the threshold. The owner (2026-12-11): "sight range is impaired by worse lighting conditions".

## Decision
Below the shared seen level nothing is seen. From it, a kind's sight range runs linearly in light level from a shared share of its full range at the threshold up to its full range, and the brightest level always gives the full range.

## Why
Linear in level, because the picture's levels are even steps on screen (D-POPK6KKQKG2YHS3Z), so a step of level is a step of what a player sees. The picture's exponent is each client's local setting, which the server never has, so the level is the one thing both agree on. Two shared values give the owner's rule; a free table per level would restate the threshold in its zeros and could only be patched whole.

## Consequences
Unless the share at the threshold is the whole range, daytime shade also shortens a mob's sight. A night-sighted kind, or a range curve of a kind's own, is a later mechanism, not a second table in content.
