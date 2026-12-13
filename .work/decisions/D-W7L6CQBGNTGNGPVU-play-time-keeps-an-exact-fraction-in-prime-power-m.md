---
status: accepted
date: 2026-12-13
read_if:
  - you change how durations are stored or compared
  - you add a tick rate
refs:
  - server/src/characters/play.rs#Play
  - server/src/characters/play.rs#RADICES
---

# D-W7L6CQBGNTGNGPVU Play time keeps an exact fraction in prime-power mixed radices

## Context
Play time must survive a change of tick rate without rounding time away, compare exactly for replacement and the keep threshold, and fit a fixed row with no heap arithmetic.

## Decision
Play is whole seconds plus a fraction of fixed width: one digit per prime, with that prime's largest power within the bound as its radix, most significant first. The radices are pinned with the save format.

## Why
The product of those prime powers is the least common multiple of every supported tick rate, so a tick at any rate is an exact number of units and long division by the rate always terminates. Fixed digits, most significant first, make lexical order duration order, so comparisons need no conversion, and nothing grows on the heap. A float or a rate-bound tick count would lose time across rate changes.

## Consequences
Raising the highest supported tick rate changes the radices and so the save format.
