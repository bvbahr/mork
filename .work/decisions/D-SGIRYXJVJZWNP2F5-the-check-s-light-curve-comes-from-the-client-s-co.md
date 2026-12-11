---
status: accepted
date: 2026-12-11
read_if:
  - you change the light curve's content or who loads it
  - you change MorkConfig's check fields
refs:
  - capi/src/state.rs#MorkConfig
---

# D-SGIRYXJVJZWNP2F5 The check's light curve comes from the client's config at init, never from the frame

## Context
The check inverts a drawn brightness to a level through the light curve the shaders draw by. That curve's exponent is view content, which is the client's: the core hands the view settings to the client (`mork_core_load_settings`) and keeps none of them.

## Decision
The core takes the curve's exponent for the check from its config at init, which the client fills from the same content its shaders read, and never from the frame judged.

## Why
- Given once at init, the exponent cannot be bent per frame to make a dark frame pass.
- Holding it to content the core reads itself would need the core to load the view content at init, a new duty for one number; the client already loads it for its shaders, so its word, given once, is the same curve.

## Consequences
- A check against a curve other than the one drawn is possible only if the client misreports its own content; the core's own load of the view content is the way to close that, should it matter.
- A core started for no check needs no curve.
