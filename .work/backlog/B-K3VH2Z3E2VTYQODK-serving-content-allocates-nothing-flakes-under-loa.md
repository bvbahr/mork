---
created: 2026-12-16
---

# B-K3VH2Z3E2VTYQODK serving_content_allocates_nothing flakes under load: the last round's network floor is read before quinn frees

## Why
A flaky gate stops game merges at random. On the loaded build host, the gate for the docs-only goal-alignment merge (2026-12-16) failed in `server/tests/allocation.rs`'s serving test. It reported "the network runtime kept 82579 bytes, as much as a payload per fetch, 39368". The floors were [7046, 7046, 89625]: the last round's sessions had not yet been freed when the floor was read. Five reruns on their own passed. No event orders quinn's frees (D-NQZOY45L24TQMRQ7), so a floor read straight after a round ends can catch them still live.

## Done-when
- The serving test's network check no longer fails on a loaded host, either because the floor waits for the frees or because the bound is moved to the `world` figure, as the decision already has for steady play.

## Notes
Pull rule: this takes the harness slot only when it blocks a game merge again, or main's CI shows it.
