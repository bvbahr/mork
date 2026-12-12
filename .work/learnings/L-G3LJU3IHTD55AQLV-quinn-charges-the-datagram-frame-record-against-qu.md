---
date: 2026-12-12
read_if:
  - you size Quinn's datagram queues or change their content validation
  - you upgrade Quinn or change the datagram ceiling
refs:
  - core/src/content/server.rs#min_datagram_send_bytes
  - core/src/net/server.rs#a_connection_carries_the_datagram_ceiling_and_limits_a_hostile_peers_credit
---

# L-G3LJU3IHTD55AQLV Quinn charges the datagram frame record against queue credit

## Observation
Quinn charges the in-memory frame record as well as the payload against datagram queue credit. The record's cost is distinct from the wire overhead that determines the largest legal payload.

## Why it matters
A queue sized for the largest legal payload alone need not have room for that payload. The private frame representation can change independently of the wire format, so the minimum needs evidence from an actual connection.
