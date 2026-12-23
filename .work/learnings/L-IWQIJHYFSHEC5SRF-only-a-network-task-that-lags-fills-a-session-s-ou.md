---
date: 2026-12-23
read_if:
  - you test what the server does with a full outbox
  - you size the outbox or batch what a tick sends
refs:
  - server/src/told.rs#Outbox
  - server/src/sim.rs#a_tick_with_every_datagram_and_the_most_edits_drops_nothing_at_min_outbox
---

# L-IWQIJHYFSHEC5SRF Only a network task that lags fills a session's outbox

## Observation
A tick's edits go out as one batch, and the outbox's least size holds the worst tick. So with valid content no load fills an outbox by itself: it fills only when the network task falls behind.

## Why it matters
An end-to-end test cannot provoke a full outbox with edits alone. What happens then is tested on the outbox itself.
