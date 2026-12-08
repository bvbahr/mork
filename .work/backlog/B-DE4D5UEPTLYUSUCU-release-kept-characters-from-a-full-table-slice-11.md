---
created: 2026-12-08
---

# B-DE4D5UEPTLYUSUCU Slice 11b's character table: kept characters released, live play counted, a lookup by player

## Why
A character played past players.keep_character_after_s is kept for good, so a table full of kept characters declines every new player for ever, and honest use alone can bring a server there. The owner kept the full-table rule and asked for a way out in slice 11b (owner, sheet 2026-12-07-identity-content). A character's play time counts a session only when it ends, so a periodic flush that wrote it as it stands would lose the live session's ticks on a crash, and a long session would never count toward keeping its character. While a takeover waits, the sim scans the whole table every tick, which costs nothing at 256 characters and would at MAX_CHARACTERS.

## Notes
For slice 11b (shared-world PLAN.md); all three are server/src/characters.rs. Merged from B-3MWPGZSHA3KFFB6N and B-XRNK5LCMMLDOPWP2.
- The longest-idle kept character goes, or an operator drops one. The characters that pile up first are the orphans: a player who lost or changed their key has no way back to the old character (no recovery, D-PGXHPDFUMPM7NPDX), so it is never played again. Keyed in server/src/characters.rs#Characters.
- A flush (D-NBS3LU6YPYZ5Y76P) adds the ticks since the seat took the character up; play time counts only at server/src/characters.rs#let_go today.
- perf: index the characters by player instead of scanning per tick while a takeover waits (server/src/sim.rs#admit, server/src/characters.rs#find). The owner kept capacity at 256 for LAN play and set the index to wait for slice 11b (owner, 2026-12-07); build it with 11b's character work, or when capacity grows.
