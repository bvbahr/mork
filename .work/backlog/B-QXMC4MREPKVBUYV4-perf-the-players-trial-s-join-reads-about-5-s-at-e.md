---
created: 2026-12-10
---

# B-QXMC4MREPKVBUYV4 perf: the players trial's join reads about 5 s at every rung, one player included

## Why
task/trial-rungs' players trial on rob1 read a join of 4.9 to 5.3 s at every rung, one player included, against D-CBCY4M2MH23FPM7A's 5 s join budget, which that trial does not judge. Whether the scenario's join is the budget's join (a player's first view whole) or something longer is not established.

## Notes
Compare with the view trial's join (2.9 s at 128 m on the same machine). Read how the players scenario times its join (tools/harness/src/trial/logs.rs, server/tests) before judging the budget on it; B-6XLF3BQTXLYEMPEQ is the view's join at 160 and 192 m.
