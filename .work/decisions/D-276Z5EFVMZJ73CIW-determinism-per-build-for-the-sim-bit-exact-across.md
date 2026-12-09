---
status: accepted
importance: cornerstone
date: 2026-12-04
read_if:
  - you write sim, worldgen or maths code
  - you consider fixed-point, floats or transcendental functions
  - you build replay, digests or desync checks
refs:
  - core/src/world/worldgen.rs
  - core/src/world/hash.rs
  - core/src/movement.rs
---

# D-276Z5EFVMZJ73CIW Determinism: per build for the sim, bit-exact across platforms for worldgen

## Context
Skelly demanded bit-exact agreement across browsers because lockstep needed it. With an authoritative server, clients never have to agree bit for bit with the server's sim. They only regenerate untouched terrain from the seed, and that terrain must match. ahg3 and rog1 went fixed-point everywhere.

## Decision
The sim is deterministic within one build: seeded per-system streams, a fixed tick, ordered systems, no wall-clock time, and floats allowed. Worldgen is bit-exact on every platform and compiler.

## Why
- Per-build determinism still gives replay, the before/after simulation digest for refactors, save continuation and reproducible bugs.
- Fixed-point everywhere would rule out off-the-shelf physics and costs effort that server authority makes unnecessary. The "expensive retrofit" warning in rog1 is about separating the sim from the view, not about floats.
- Bit-exact worldgen is what makes "seed plus edited chunks" streaming possible, and the client checks it against the server's hash on every chunk load.

## Consequences
- Worldgen uses integer or owned maths only: no platform libm, no FMA contraction, enforced mechanically.
- A replay or digest is valid only for the build that made it. The build identity and the behaviour digest are kept separate (skelly conflated them, and every refactor churned its save identity).
