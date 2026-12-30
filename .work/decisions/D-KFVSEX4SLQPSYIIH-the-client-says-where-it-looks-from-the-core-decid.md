---
status: accepted
importance: structural
date: 2026-12-05
read_if:
  - you change which chunks a client wants, lets go or keeps
  - you add a client call that asks for or drops chunks one by one
  - you size a session's chunks, columns or mesh pages against the view distance
refs:
  - core/src/replica.rs#Replica
  - core/src/replica/squares.rs#Replica
  - capi/src/ffi.rs#mork_core_look_from
---

# D-KFVSEX4SLQPSYIIH The client says where it looks from; the core decides which chunks to hold

## Context
Until the interest slice the C client asked for a fixed cube of chunks one by one and never let any go, so the session held whatever had been asked for. A view distance that follows the camera needs an order for what to ask for first and a rule for what to give up when the session is full, and both depend on tables only the core has: which chunks are held, which jobs are under way, which columns light which chunks.

## Decision
The client states only the chunk it looks from (amended with the view settings, 2026-12-23). How far it sees is the player's choice, which the core keeps, and three things are told apart: the choice, what the session was sized for at its join, and the distance in use, which is the choice held to the session's size until a rejoin. The core owns the rest: each pump it asks for the nearest chunks within that view distance that are missing, a bounded number, and when the session has no room for one it lets go the wanted chunk farthest outside the view distance. Room the session has beyond the view distance is therefore chunks kept behind. A chunk let go gives its entry, slots, mesh pages and its share of the columns back, and the server is told so it follows the chunk no longer. The calls that want or let go a single chunk stay, for tests and tools.

On the new ground the same holds for the map's squares: the core keeps those that the held volume touches, four at most, and nobody asks for one by hand (task/client-squares).

## Why
The order and the eviction are one mechanism over state the client cannot see, so splitting them across the C API would have the client mirror the core's tables and drift from them. Farthest-outside-first keeps what a player who turns back would want and needs no tuning value. Bounding the changes per pump keeps the pump within a system's share of the frame (D-CBCY4M2MH23FPM7A). Keeping everything in tables laid in the session block keeps play free of allocation (D-VJ4AJBXXRDPTBKNA). A square kept for every place ever visited had no such bound: it grew for as long as one walked.

## Consequences
A session's room beyond its view distance is its hysteresis: with none, a step back fetches again what the step forward let go. The view distance is a box of horizontal and vertical reach around one chunk, and the held volume's room beyond it is a ring on the ground only, so a vertical step still swaps a whole slab (B-KNPYPSBAFAV4TXTJ, not pursued: vertical crossings are rare). Jobs for a chunk let go are orphans whose completions only return what they held, which every new kind of job must also do.
