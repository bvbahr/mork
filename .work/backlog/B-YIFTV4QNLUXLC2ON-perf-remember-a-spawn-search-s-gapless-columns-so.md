---
created: 2026-12-10
---

# B-YIFTV4QNLUXLC2ON perf: remember a spawn search's gapless columns, so a walled seat costs one candidate

## Why
task/spawn-next-column's search steps down a pillar one body-height at a time, so each walled candidate column costs about 0.2 ms (deb15 debug-ish, loaded): one pillar 0.52 ms, a body-wide pillar 1.06 ms, a fully walled seat 1.50 ms. A tick admitting up to 8 joins to a walled seat could reach about 12 ms against the 8 ms tick budget. Remembering columns with no gap tall enough over their ground would rule out later candidates that cover them.

## Notes
Not measured on the reference machine. Judge in the world scenario once slice/test-shape lands it.
- next-seat (owner, walled-seat-0) multiplies it: about 1.5 ms per walled vacant seat tried; with 8 players and seven walled vacant seats one join is about 10 ms, past the 8 ms tick. Options: remember gapless columns (this item), or cap the seats a tick searches and send the rest back to the gate for the next tick.
