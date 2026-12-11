---
created: 2026-12-04
---

# B-HJKT3FBRVACT5PKE Measure the handshake's bytes and connect time on the reference machine

## Why
Join to playable is budgeted at 5 s on a LAN (D-CBCY4M2MH23FPM7A), and the handshake grew a round trip and an announcement; without a stamped figure, a growth shows only as a slower join.

## Notes
perf. The join now takes Hello, Announce, Join and Welcome, about 300 bytes of announcement and one more round trip. D-CBCY4M2MH23FPM7A gives join to playable 5 s on a LAN; the instruments measured 74.7 ms before the split. Stamp the join's bytes each way and connect to Welcome in the world scenario's join phase (server/tests/support/world.rs, `Crowd::join`, which `scenario-world` measures), so a later growth of the announcement shows. Today the announcement sends a fixed table of asset-pack names however many entries are used (core/src/protocol.rs, ANNOUNCEMENT_BYTES): a wire-format change can change its size, adding an asset pack within that table cannot.
