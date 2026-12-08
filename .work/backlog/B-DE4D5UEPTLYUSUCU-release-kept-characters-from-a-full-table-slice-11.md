---
created: 2026-12-08
---

# B-DE4D5UEPTLYUSUCU Release kept characters from a full table (slice 11b)

## Why
A character played past players.keep_character_after_s is kept for good, so a table full of kept characters declines every new player for ever, and honest use alone can bring a server there. The owner kept the full-table rule and asked for a way out in slice 11b (owner, sheet 2026-12-07-identity-content).

## Notes
For slice 11b (shared-world PLAN.md). The longest-idle kept character goes, or an operator drops one. The characters that pile up first are the orphans: a player who lost or changed their key has no way back to the old character (no recovery, D-PGXHPDFUMPM7NPDX), so it is never played again. Keyed in server/src/characters.rs#Characters.
