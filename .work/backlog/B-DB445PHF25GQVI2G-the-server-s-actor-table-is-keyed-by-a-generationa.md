---
created: 2026-12-08
---

# B-DB445PHF25GQVI2G The server's actor table is keyed by a generational handle before mobs arrive

## Why
D-JVZKFAZKHJMQBQBJ keys actor tables by a generational handle; the core's table is (core/src/actors/table.rs), but the server's is keyed by slot plus an incarnation that wraps within a few bits (server/src/actors.rs). Mobs churn slots, and a wrapping incarnation is where a stale id reaches a new actor.

## Notes
Owner, 2026-12-08: the server adopts the handle before mobs (B-AKJYSKDQR6PKSYQO); the wire keeps the slot as its id.
- The wire's incarnation is five bits since task/devtools-tracer (32 of an id told apart, was 128; D-WVI7RZ4E2DOVIKAN), so it wraps four times sooner.
