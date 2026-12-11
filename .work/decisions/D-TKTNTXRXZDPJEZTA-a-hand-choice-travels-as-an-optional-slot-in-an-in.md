---
status: accepted
importance: structural
date: 2026-12-10
read_if:
  - you change how a player chooses what they hold
  - you add an input field the server bounds by content
refs:
  - server/src/session.rs#carry_inputs
  - server/src/characters.rs#Kits
  - server/src/pilot.rs
---

# D-TKTNTXRXZDPJEZTA A hand choice travels as an optional slot in an input, judged where inputs are read

## Context
task/hand let a player choose a kit slot to hold (slice/night), the first input whose valid range only content knows.

## Decision
- An input carries a hand choice only when the player chooses, as an optional slot, never the absolute slot every input.
- A slot past the world's kit is judged in the session's input reader, as a malformed input with field, value, bound and peer in the log; the sim takes only slots there are.
- A refused input's hand choice is dropped with it, as its build is; choosing again is the player's.

## Why
- The hand stays the server's: kept across sessions with no client needing to know it, and a later server-side change of hand (an item used up, a script) never fights a client's stale idea of it.
- A bound only content tells is a breach of a well-formed input, so it belongs where declines are judged, and the sim stays free of input checks.
- Keeping a choice until an input carrying it is accepted would need the client to track acknowledgements for the hand alone; the client already hears refusals.

## Consequences
- An input grows by one byte; the server adds one bound check an input.
- A movement mode travels the same way, sent only when chosen (`Message::Input`'s `mode`). The wire refuses a mode it does not name, and the sim, not the session's reader, denies one the server does not admit.
