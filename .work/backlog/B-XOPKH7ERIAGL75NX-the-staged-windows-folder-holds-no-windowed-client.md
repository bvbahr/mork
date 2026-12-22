---
created: 2026-12-22
---

# B-XOPKH7ERIAGL75NX The staged Windows folder holds no windowed client, content or assets, and CI never runs that client

## Why
`windows-stage.sh` stages what CI's Windows job runs, which is the tests and the console programs. Someone who wants to play on Windows puts the folder together by hand from three builds, and a fault in the windowed client's start shows only on a player's machine (D-W3SPMXD4LR43EUIB's probe was tried under wine alone).

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
From task/windows-gl (U-FWBHAC5ORBAEMFJ4). CI's Windows runner has no GPU: at the least it could check that the client refuses with its line and exit 1.
