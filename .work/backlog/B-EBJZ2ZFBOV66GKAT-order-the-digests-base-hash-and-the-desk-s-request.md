---
created: 2026-12-04
---

# B-EBJZ2ZFBOV66GKAT Order the digests' base hash and the desk's requests deterministically

## Why
A subscription's base hash depends on delivery timing and operator desk requests apply in the order callers reach the lock, so two runs of the same inputs can send different digests and apply operator edits in a different order. Neither changes the authoritative world today; a replay of the server's input log (D-4SQBHPR4NLSROU5T) or a cross-run digest check would see them differ.

## Notes
Order both before whichever unit first builds a replay or compares digests across runs; no PLAN slice owns that yet (6b closed without it). Anything player-facing must not go through the desk.
