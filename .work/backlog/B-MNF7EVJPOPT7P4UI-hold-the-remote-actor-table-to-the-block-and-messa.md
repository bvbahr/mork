---

---

# B-MNF7EVJPOPT7P4UI Hold the capi's remote-actor table to the session block

## Why
The frozen session block is meant to hold everything mork owns of a session (D-VJ4AJBXXRDPTBKNA); the capi's table of remote actors (capi/src/remotes.rs) is not in it.

## Notes
Lay the table in the session block, sized from the announced actor cap, and hold it with the counting-allocator test. The datagram half of this item is done: every message at its fullest is held to the datagram by a test (core/src/protocol.rs, every_datagram_message_at_its_fullest_fits_a_datagram).
