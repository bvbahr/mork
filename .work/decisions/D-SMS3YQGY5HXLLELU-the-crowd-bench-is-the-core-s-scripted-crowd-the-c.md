---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - you work on the crowd bench (`harness run crowd`) or the client's scripted crowd
  - you add or change a C API call that touches actors
refs:
  - capi/src/crowd.rs#Crowd
  - capi/src/ffi.rs#mork_core_crowd_stand
---

# D-SMS3YQGY5HXLLELU The crowd bench is the core's scripted crowd; the C API steers no actor

## Context
The crowd bench (crowd.sh, now `harness run crowd`) spawned 64 to 4096 actors from the C client and steered each one through six C API calls (spawn, despawn, set motion, start attack, start flinch, set head yaw). Those calls took any row's handle, a remote one included, so a client could override the server's word on an actor (D-B55FU43Y54ZJ5EEM). The zombie slice's task 4 meant to feed the bench through the remote path instead, but that wire carries state, last build, chasing and wielded only, no head yaw, flinch or mob attack, and at most MAX_ACTORS (31) actors a datagram.

## Decision
The bench's crowd is a scripted crowd the client's core runs itself (`capi/src/crowd.rs`), stood once by `mork_core_crowd_stand` with a count, a kind and a corner, and scripted inside the actors pump before the table's own step. The C API has no call that spawns, despawns or steers a table actor.

## Why
- A client must not write table actors: what it shows of others is the server's.
- The bench must stay comparable with its earlier runs: same scenario, same kinds and draws, same drawn, triangle and bone counts, timed as `ActorsScript` as before.
- The remote path cannot carry the bench's load or its actions without growing the wire for a benchmark's sake.

## Consequences
- The crowd's room is carved from the session block with the table (D-VJ4AJBXXRDPTBKNA); standing and scripting it allocate nothing.
- Ordinary play's client-only crowd (content's `world.actors`) is stood the same way.
- A new crowd behaviour is Rust in capi, tested there; the C client only says how many, of what kind, where.
- The bench's name, arguments and output lines are unchanged by it, and by its move into the harness (`harness run crowd [actors]`).
