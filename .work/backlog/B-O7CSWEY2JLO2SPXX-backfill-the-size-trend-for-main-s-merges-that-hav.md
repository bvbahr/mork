---
created: 2026-12-11
---

# B-O7CSWEY2JLO2SPXX Backfill the size trend for main's merges that have no line

## Why
D-KYQJMLQT7PWN4AUQ asks for a line per code merge to main (records-only `.work/` merges owe no size line; owner, 2026-12-13); the code merges between the owner's ruling and task/size-trend's merge that have none are: 4921649f (queue-counters), dc20836f (gate-startup), 00d9ffc7 (first-frame), and b8acd1b8 (review-38-fixes).

## Notes
`mise run sizes` at each, about 90 s cold. Fill when a bisect needs them, or at once in a quiet stretch.
