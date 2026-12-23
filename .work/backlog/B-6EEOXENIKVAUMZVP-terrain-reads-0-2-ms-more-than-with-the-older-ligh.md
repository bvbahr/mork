---
created: 2026-12-23
---

# B-6EEOXENIKVAUMZVP Terrain reads 0.2 ms more than with the older light grid where carried light covers little

## Why
The packed levels save over a millisecond with seven carriers, but frame-players and the near lit crowd read about 0.2 ms more terrain time on the reference machine, unexplained and inside the budget.

## Done-when
<!-- Optional. Write one observable outcome per line, starting each with "- ". -->

## Notes
frame-players' terrain p99 5.54 to 5.73 ms, the near lit crowd's terrain 0.25 ms more (task/corner-grid, 2026-12-23). The actors' shader still takes eight reads a light, which the packed blocks could serve with fewer.
