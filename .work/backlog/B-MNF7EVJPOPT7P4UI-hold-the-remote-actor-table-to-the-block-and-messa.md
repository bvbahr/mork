---
created: 2026-12-05
---

# B-MNF7EVJPOPT7P4UI Hold the remote-actor table to the block and messages to the datagram budget

## Why
The frozen block is meant to hold the server's memory exactly, and every message is meant to fit its datagram; two walk additions are not held to that.

## Notes
- The capi's table of remote actors is not in the session block.
- Every message at its fullest is held to the datagram by a test since the datagram ceiling (core/src/protocol.rs, every_datagram_message_at_its_fullest_fits_a_datagram).
