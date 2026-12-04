---
status: accepted
date: 2026-12-04
read_if:
  - you change worldgen or the numbers that shape terrain
  - you add a number a designer or modder would tune
refs:
  - core/src/world
---

# D-QM2KRIGLVLWDQP7E Worldgen's shape numbers are content, covered by the structural identity

## Context
The world slice keeps worldgen's shape numbers as named constants in code. The pillars read numbers a designer tunes as content, and worldgen must be bit-exact across platforms (D-276Z5EFVMZJ73CIW). Keeping them in code until the moddable milestone was offered; the owner asked whether that was a shortcut that accrues interest, and it is: every worldgen change until then is a code change, and moving the numbers later rewrites worldgen's interface once more.

## Decision
Worldgen's shape numbers live in content from slice 5b, and worldgen chooses blocks by role from content, never by name. They are part of the structural identity (D-2SMYAVH65PNJUJ37), so a changed number refuses old saves rather than corrupting them. Clients receive them with the content before generating.

## Why
Code is logic and content is moddable. Settling it now costs one interface; deferring it costs that plus every change made in code meanwhile.

## Consequences
The world slice's constants move into base content in 5b. Bit-exactness now covers numbers loaded from content, so they are integers or fixed-point, never floats parsed per platform.
