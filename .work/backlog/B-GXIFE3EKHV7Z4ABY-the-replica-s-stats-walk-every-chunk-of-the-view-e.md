---
created: 2026-12-05
---

# B-GXIFE3EKHV7Z4ABY The replica's stats walk every chunk of the view each pump

## Why
The view's counts of chunks held and meshed are found by reading each entry of the window whenever the stats are read, which the pump does every frame.

## Notes
perf. About 10 us of a pump on the shipped view of 2197 chunks, against a 3 ms share; derived on read so it cannot drift. Keep running counts only if the view grows enough for this to show: slice 7 (fit) holds 14157 chunks, so measure it there once fit is on main.
