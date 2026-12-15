---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - giving a kind a movement mode, or changing how the server admits one
  - letting a kind pass through blocks, or tuning noclip apart from flight
refs:
  - core/src/content/habitus.rs#MorkFlight
  - core/src/content/habitus.rs#fastest_flight
  - server/src/devtools.rs#admission
---

# D-TCYKJKATCXJSE3NR A kind flies only by a habitus flight part, and the server judges its grant before the kind

## Context
Flight is a movement mode the server grants (the slice's grant, `devtools.grant`) to a player whose kind can fly. Both the grant and the kind can say no, and the welcome tells the client which.

## Decision
- Flight is an optional `flight` part of a kind's habitus: a kind flies only when its content states it, with speeds the load holds to the step's held reach at the tick rate.
- The server judges its grant before the kind, so a server that grants nobody says NotGranted whatever the kind.
- Flying through blocks (the `fly_through` mode, the base's Noclip) is an optional habitus part of its own, `fly_through`, of flight's shape and under the same rule, not a property of flight; its speeds count among the kind's fastest wherever those are held to the reach or read (task/devtools-noclip, U-ORDM2HGJFZNFVCKL).

## Why
- Which kinds can fly is game content (D-3POLEMZNRYHNLS6C, D-X2RP3UPR2HQ62XAI); a part a kind must state keeps a kind that never mentions flight from flying by default.
- A part apart keeps a kind that flies from passing through walls once a brain or a grant asks it to (a bird that flies does not phase; a ghost that phases need not fly), and lets noclip be tuned apart from flight.
- The grant is the server's policy for every player; telling a player first that their kind cannot fly on a server that grants nobody would send them looking at the wrong cause.

## Consequences
A mob or a second game's kind flies, or passes through blocks, by stating the part, with no code change; a server's grant (everyone, nobody, later its admins) decides for players alone. A faster fly-through part widens what reads the kind's fastest speed, such as the client's crowd margin for predicted builds, for every player of that kind.
