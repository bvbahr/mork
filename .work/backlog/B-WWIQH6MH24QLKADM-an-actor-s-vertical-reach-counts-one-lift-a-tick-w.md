---
created: 2026-12-21
---

# B-WWIQH6MH24QLKADM An actor's vertical reach counts one lift a tick where a walk can take two

## Why
A grounded walker lifts by its step height on x and again on z within one tick, and a jump does not stop it, but `MorkHabitus::validate_against_tick` charges one. A legal kind (4 m tall, 1.5 m step, 60 m/s jump) can put its head above the ground that a step holds. No shipped kind comes near; a mod's could.

## Done-when
- The validation counts both lifts, and a test at the legal extremes fails when it counts one

## Notes
- Found by ramps-model, whose cap counts both (core/src/world/slope/reach.rs, `consumers`)
