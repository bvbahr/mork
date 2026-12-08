---
date: 2026-12-08
read_if:
  - you send QUIC datagrams with quinn
  - a datagram send fails or a client drops as gone
refs:
  - core/src/net/server.rs#Ticker
  - core/src/protocol.rs#MAX_DATAGRAM_BYTES
---

# L-3MXVEABVMDFHWFUF quinn's max_datagram_size depends on the peer's connection-id length, and a too-large send reads as a closed connection

## Observation
At the least MTU (1200) quinn reports max_datagram_size as 1200 less the short header (1 + the peer's connection-id length + 4 + 16) less 9 for the frame: 1162 with quinn's default 8-byte ids, 1150 at the 20-byte maximum a client may choose. A larger send is refused with TooLarge, which a caller checking only is_ok() cannot tell from a closed connection.

## Why it matters
A test with quinn's default ids passes with 12 bytes of slack that a 20-byte-id client does not have, so the ceiling's test builds its endpoint with 20-byte ids.
