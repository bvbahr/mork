---
date: 2026-12-10
read_if:
  - you measure the client's heap across joins
  - you change the trust probe, connection refusal or retry after first trust
refs:
  - server/tests/allocation.rs#a_join_fetches_the_content_once_and_the_joins_after_take_it_from_the_cache
  - core/src/net/client.rs#join
---

# L-VW2O3TL4FQFTGS4G A client's first join to a new server is two connections, and the first drains after its close

## Observation
The question of trust and the join are two connections; the first one's transport state lingers on the client's runtime for a while after it closes. Any immediate reconnect after a trust-probe exit can race the probe's close at capacity, so a refusal right after the probe can be the client's own probe still holding the last place. Sharing an endpoint would make waiting for the probe's drain wait out the refused handshake's drain timer too (L-6O73CHXF4XXRWPYQ).

## Why it matters
A heap measured across joins compares joins of a player who already trusts the server, from a settled heap; otherwise the first connection's drain reads as a leak. Every trust-probe exit drains the probe endpoint and opens a bounded, capped-backoff retry window (each retry on its own endpoint, carried across forgetting a pin; see L-6O73CHXF4XXRWPYQ) so a join right after a probe does not falsely fail as full while the server releases the probe's place.
