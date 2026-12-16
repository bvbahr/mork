---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you change how actors' carried light reaches the light slots, or what happens to an actor of an unknown kind or out of the world
refs:
  - core/src/replica/lights.rs#light_told
  - capi/src/state.rs#light_told
---

# D-SQ2DTK2XMIEMFHXM An actor the client cannot light is told to the slots as unlit

## Context
The client's light slots hold a carried light for the lit actors of the told set nearest the eye, as many as there are slots (D-KVS3DS6QHWFJRKUP), reconciled against the set as it stands. An actor of a kind the client's content lacks, or whose body or eye leaves the world, has no light the client can compute.

## Decision
Such an actor counts as unlit in the reconciliation, so a slot it held is withdrawn, rather than left as it was.

## Why
Leaving it would keep its old light in place after the actor stopped being lightable; unlit is the one state that both clears the picture and keeps the slots matching the told set.

## Consequences
An actor whose kind the client lacks shows no glow until the content is there; one that steps out of the world loses its glow at once.
