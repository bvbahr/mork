---
date: 2026-12-12
read_if:
  - a test counts repairs, resends or losses on a clean link
  - a test's premise is that no datagram is lost
refs:
  - server/src/sim.rs#send
  - server/tests/world.rs#the_roof_is_known_on_a_lossy_link_by_its_digests
---

# L-WSVEY3N6VL7LSZIF A clean link loses nothing on the wire only: QUIC datagrams and a loaded outbox still lose them

## Observation
The roof test assumed a link with no impairment delivers every datagram, and counted repairs on that premise. It
flaked on the loaded build host: QUIC may lose, reorder or evict a datagram with no loss on the wire, and the server's
outbox drops one when its network task runs late (`send`). The outbox's drop count proves no delivery either, since a
datagram that left can still be lost.

## Why it matters
A count of repairs, resends or losses on a clean link is a figure to report, not a check; a check holds only what no
loss can break, such as that a client never applies more deltas than there were edits. It stops being true only if
the replica's traffic moves to a reliable stream.
