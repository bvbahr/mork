---
date: 2026-12-05
read_if:
  - you drive edits from many threads
  - you change the edit desk
refs:
  - server/src/desk.rs
---

# L-V7VXVJ6B552HKA7J The edit desk's wake-all starves it under many editor threads

## Observation
The desk takes requests with a try-lock, and its condition variable wakes every waiting editor at each reply. 32 editor threads managed about 80 edits a second; 4 managed about 6400.

## Why it matters
A test or a tool that edits from many threads measures the herd, not the sim; until the desk wakes only the editor it answered, drive it from few threads.
