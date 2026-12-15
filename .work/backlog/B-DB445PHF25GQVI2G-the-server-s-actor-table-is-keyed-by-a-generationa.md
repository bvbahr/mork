---
created: 2026-12-08
priority: '3'
---

# B-DB445PHF25GQVI2G The server still uses wrapping wire identities for actors, hunt targets and desk handles

## Why
D-JVZKFAZKHJMQBQBJ keys actor tables by a generational handle; the core's table is (core/src/actors/table.rs), but the server's is keyed by slot plus an incarnation that wraps within a few bits (server/src/actors.rs). Mobs churn slots, and a wrapping incarnation is where a stale id reaches a new actor.

## Notes
Owner, 2026-12-08: the server adopts the handle before mobs (B-AKJYSKDQR6PKSYQO); the wire keeps the slot as its id.
The wire's incarnation is five bits since task/devtools-tracer (32 of an id told apart, was 128; D-WVI7RZ4E2DOVIKAN), so it wraps four times sooner.
- Overarching review 43 (finding 1) finds this a defect on main: the zombie tracer brought mobs, yet server/src/actors.rs still keys actors by slot and an incarnation wrapped modulo the wire's INCARNATIONS (five bits, core/src/protocol.rs, D-WVI7RZ4E2DOVIKAN), and the server now acts on that pair: server/src/desk.rs names it ActorHandle, server/src/sim.rs uses it to retain a hunt target, remove a mob and read perception, and server/src/mobs.rs keys the brain by slot with the target's slot and u8 incarnation. Slice/zombie DESIGN.md accepts the wire's wrap for the desk, but D-WVI7's reason for accepting it was that the consequence was cosmetic, and the identity now guards authoritative actions. No later ruling supersedes the owner's answer above. Carry it out for the server's actors, hunt targets and desk handles, keeping the wire identity separate as the owner directed.
- Overarching review 46 (finding 5): `78aaf23b` added another consumer of the 5-bit wrapping `incarnation: u8` — `WanderStream::for_mob` (`server/src/mobs.rs`, called from `server/src/sim.rs#Sim::register_mob`), which reuses the same PRNG seed after 32 spawns in a slot; switch it to the server's generational handle too.
