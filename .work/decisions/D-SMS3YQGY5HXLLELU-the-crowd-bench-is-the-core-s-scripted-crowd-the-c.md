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
  - capi/src/ffi.rs#mork_core_crowd_stand_counts
---

# D-SMS3YQGY5HXLLELU The crowd bench is the core's scripted crowd; the C API steers no actor

## Context
The crowd bench (crowd.sh, now `harness run crowd`) spawned 64 to 4096 actors from the C client and steered each one through six C API calls (spawn, despawn, set motion, start attack, start flinch, set head yaw). Those calls took any row's handle, a remote one included, so a client could override the server's word on an actor (D-B55FU43Y54ZJ5EEM). The zombie slice's task 4 meant to feed the bench through the remote path instead, but that wire carried state, last build, chasing and wielded only at the time, no head yaw, flinch or mob attack, and at most 31 actors a datagram. It has since taken a mob's swing on (D-3SOHCVQ423MB7P2D), which the bench still scripts.

## Decision
The bench's crowd is a scripted crowd the client's core runs itself (`capi/src/crowd.rs`), stood once, and scripted inside the actors pump before the table's own step. It is stood by `mork_core_crowd_stand` with a count, a single kind (or `MORK_ACTOR_KIND_MIXED` for a uniform mix) and a corner, or by `mork_core_crowd_stand_counts` with a count per kind (`MorkContent::actor_counts`) and a corner: the counted mix is placed the same for the same counts and the same framing, so that each kind comes out as counted. The C API has no call that spawns, despawns or steers a table actor.

## Why
- A client must not write table actors: what it shows of others is the server's.
- The bench must stay comparable with its earlier runs, by a fixed contract: the same scenario, population (kinds and counts), framing (placement and camera) and timing (`ActorsScript` as before). The geometry drawn is not part of that contract, as the renderer under test changes it: a figure compares only with runs of the same geometry, so a baseline is recorded for each.
- The remote path cannot carry the bench's load or its actions without growing the wire for a benchmark's sake.

## Consequences
- The crowd's room is carved from the session block with the table (D-VJ4AJBXXRDPTBKNA); standing and scripting it allocate nothing.
- Ordinary play's client-only crowd (content's `world.actors`) is stood the same way.
- A new crowd behaviour is Rust in capi, tested there; the C client only says how many, of what kind, where.
- The bench's name, arguments and output lines are unchanged by it, and by its move into the harness (`harness run crowd [actors]`).
- There are two framings of the same crowd, and their figures do not compare. The far one, the grid of every run up to 2026-12-22 and still the baseline, stands the whole crowd past the start of level 2. The near one (`crowd-d256-near`, `crowd-d256-night-near`) stands content's shares of it (`world.crowd_bands`) in bands around the eye.
- The geometry baselines are separate, all of the far framing. Before LOD (slice/crowd-draw, before 2b) every actor was drawn whole, one draw per kind, and the bogling bench's GPU share held 3.95 of 4 ms at 256 actors. From 2b (D-R37EWRSJYI4E3JIJ) the bench's crowd stands past the start of level 2, so every measured rung's final upload showed all actors at level 2 in two draws, and the share is 1.1 ms at 256 and 0.7 ms at 128, held to 768. The two do not compare; each run says which it is.
- Moving the 128-actor reference (D-NDLPFZEBKPAENHEZ) stays the owner's call.
