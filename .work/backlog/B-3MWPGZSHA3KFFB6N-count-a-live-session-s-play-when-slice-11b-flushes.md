---
created: 2026-12-08
---

# B-3MWPGZSHA3KFFB6N Count a live session's play when slice 11b flushes a character

## Why
A character's play time counts a session only when it ends (server/src/characters.rs#let_go). A periodic flush (D-NBS3LU6YPYZ5Y76P) that wrote it as it stands would lose the live session's ticks on a crash, and a long session would never count toward keeping its character for good.

## Notes
For slice 11b: the flush adds the ticks since the seat took the character up.
