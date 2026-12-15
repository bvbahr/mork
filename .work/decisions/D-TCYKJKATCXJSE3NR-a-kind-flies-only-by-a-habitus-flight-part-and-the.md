---
status: accepted
importance: structural
date: 2026-12-15
read_if:
  - giving a kind a movement mode, or changing how the server admits one
refs:
  - core/src/content/habitus.rs#MorkFlight
  - server/src/devtools.rs#admission
---

# D-TCYKJKATCXJSE3NR A kind flies only by a habitus flight part, and the server judges its grant before the kind

## Context
Flight is a movement mode the server grants (the slice's grant, `devtools.grant`) to a player whose kind can fly. Both the grant and the kind can say no, and the welcome tells the client which.

## Decision
- Flight is an optional `flight` part of a kind's habitus: a kind flies only when its content states it, with speeds the load holds to the step's held reach at the tick rate.
- The server judges its grant before the kind, so a server that grants nobody says NotGranted whatever the kind.

## Why
- Which kinds can fly is game content (D-3POLEMZNRYHNLS6C, D-X2RP3UPR2HQ62XAI); a part a kind must state keeps a kind that never mentions flight from flying by default.
- The grant is the server's policy for every player; telling a player first that their kind cannot fly on a server that grants nobody would send them looking at the wrong cause.

## Consequences
A mob or a second game's kind flies by stating a flight part, with no code change; a server's grant (everyone, nobody, later its admins) decides for players alone.
