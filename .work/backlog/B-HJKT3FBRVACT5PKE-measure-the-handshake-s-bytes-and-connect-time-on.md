---
created: 2026-12-04
---

# B-HJKT3FBRVACT5PKE Measure the handshake's bytes and connect time on rob1

## Why
TODO: the need or problem, and who has it.

## Notes
perf. The join now takes Hello, Announce, Join and Welcome, about 300 bytes of announcement and one more round trip. D-CBCY4M2MH23FPM7A gives join to playable 5 s on a LAN; the instruments measured 74.7 ms before the split. Stamp the join's bytes each way and connect to Welcome in the bench, so a later growth of the announcement (5b's packs) shows.
