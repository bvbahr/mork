---
status: accepted
date: 2026-12-10
read_if:
  - you change how actors' carried light reaches the light slots, or what happens to an actor of an unknown kind or out of the world
refs:
  - core/src/replica/lights.rs#light_actor
  - capi/src/state.rs#light_actor
---

# D-SQ2DTK2XMIEMFHXM An actor the client cannot light is told to the slots as unlit

## Context
The client's light slots hold a carried light per lit actor in view, and each frame's count of slots taken must close. An actor of a kind the client's content lacks, or whose body or eye leaves the world, has no light the client can compute.

## Decision
Such an actor is told to the slots as unlit, so a slot it held is withdrawn, rather than skipped.

## Why
A skipped actor would keep its old slot's light in place and leave the frame's count unclosed; unlit is the one state that both clears the picture and keeps the slots' bookkeeping exact.

## Consequences
An actor whose kind the client lacks shows no glow until the content is there; one that steps out of the world loses its glow at once.
