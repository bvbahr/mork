---
created: 2026-12-16
---

# B-K3VH2Z3E2VTYQODK serving_content_allocates_nothing flakes under load: the last round's network floor is read before quinn frees

## Why
A flaky gate stops game merges at random. On the loaded build host, the gate for the docs-only goal-alignment merge (2026-12-16) failed in `server/tests/allocation.rs`'s serving test. It reported "the network runtime kept 82579 bytes, as much as a payload per fetch, 39368". The floors were [7046, 7046, 89625]: the last round's sessions had not yet been freed when the floor was read. Five reruns on their own passed. No event orders quinn's frees (D-NQZOY45L24TQMRQ7), so a floor read straight after a round ends can catch them still live.

## Done-when
- The serving test's network check no longer fails on a loaded host: the unordered live-byte assertion is removed (done in review 61's fix round), with the serving counts, the negative control, the exact sim and generation allocation assertions and the `allocation.serving.network_rise` report kept.
- The no-copy guarantee of the served payload is still checked, at the shared `Bytes` handoff (`shared.payload.clone()`, server/src/session.rs), independently of quinn's heap: not yet, the test no longer asserts it. No other sleep or larger threshold stands in for it.

## Notes
Removed in review 61's fix round: the assertion that the network runtime's live-byte rise stayed under a payload per fetch. It broke D-NQZOY45L24TQMRQ7, which makes that heap a figure, not an assertion, as no event orders quinn's frees; the session-ended counter does not order them either. The existing `world` live-byte figure measures the walk, not repeated content fetches, so it does not cover serving.

Pull rule: this takes the harness slot only when it blocks a game merge again, or main's CI shows it.
