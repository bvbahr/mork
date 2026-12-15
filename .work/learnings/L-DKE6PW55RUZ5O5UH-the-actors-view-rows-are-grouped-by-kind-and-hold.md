---
date: 2026-12-07
read_if:
  - you read the client's actor rows, or write a client system over them
refs:
  - capi/src/crowd.rs
---

# L-DKE6PW55RUZ5O5UH The actors' view rows are grouped by kind and hold remote players too

## Observation
A client's actor rows come grouped by kind, and the player's own actor sits among the other players of its kind; the bench's crowd, then in the C client, read other players' rows as its own until dig.

## Why it matters
A client system that assumes its own actors come first misreads the moment a second player joins; find one's own row by its id.
