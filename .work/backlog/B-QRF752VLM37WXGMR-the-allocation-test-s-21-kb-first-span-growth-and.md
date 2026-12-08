---
created: 2026-12-08
---

# B-QRF752VLM37WXGMR The allocation test's 21 KB first-span growth and its 128-byte allocation are unexplained

## Why
server/tests/allocation.rs measures after a warm-up because its first measured span grew the network heap by about 21 KB and made one 128-byte allocation that no one has traced; a warm-up that hides an unexplained allocation can hide a real one later.

## Notes
Trace the first span's allocations by call site (B-HFQL4VYHNZAJF3MU) and either explain them in the test or remove them.
