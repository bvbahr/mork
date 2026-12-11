---
date: 2026-12-10
read_if:
  - you measure the client's heap across joins
refs:
  - server/tests/allocation.rs#a_join_fetches_the_content_once_and_the_joins_after_take_it_from_the_cache
---

# L-VW2O3TL4FQFTGS4G A client's first join to a new server is two connections, and the first drains after its close

## Observation
The question of trust and the join are two connections; the first one's transport state lingers on the client's runtime for a while after it closes.

## Why it matters
A heap measured across joins compares joins of a player who already trusts the server, from a settled heap; otherwise the first connection's drain reads as a leak.
