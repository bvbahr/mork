---
created: 2026-12-10
---

# B-QXMC4MREPKVBUYV4 perf: the players trial's join reads about 5 s at every rung, one player included

## Why
task/trial-rungs' players trial on rob1 read a join of 4.9 to 5.3 s at every rung, one player included, against D-CBCY4M2MH23FPM7A's 5 s join budget, which that trial does not judge. Whether the scenario's join is the budget's join (a player's first view whole) or something longer is not established.

## Notes
Compare with the view trial's join (2.9 s at 128 m on the same machine). Read how the players scenario times its join (tools/harness/src/trial/logs.rs, server/tests) before judging the budget on it; B-6XLF3BQTXLYEMPEQ is the view's join at 160 and 192 m.
- 2026-12-11: the measured `world` scenario's viewer has failed the 5 s join in every judged run on the reference machine, `viewer.join_to_playable` 5.44 to 5.56 s beside the crowd at its full view distance, while the frame client's own connect-to-playable read 3.2 to 3.4 s (slice/test-shape's Evidence). Which of these is the budget's join is this item's question too; the breach is the owner's call on drive-calls/2026-12-11-scenario-breaches. Overarching review 36, finding 5.
- Answered by task/join-split: the players trial and viewer had included the meshing tail. Both now time every wanted chunk held, like the C client and D-CBCY4M2MH23FPM7A. The owner kept 5 s with the tail report-only. The three scenario-world runs at 544f8ffa reached held in 3.08–3.18 s; those are viewer timings, not new players rungs.
