---
created: 2026-12-04
---

# B-ZD6EKICRGMLAYAMH Cache or cheapen regenerating unedited chunks for the server's answers

## Why
TODO: the need or problem, and who has it.

## Notes
perf. With the unbounded hash cache gone, the server regenerates an unedited chunk for every non-full want to answer its hash. Off-tick work p99 stays under 0.7 ms on rob1, so it is cheap today; revisit with the view-distance target and the player count, a bounded cache sized from content being the likely answer.
- Narrowed by D-NQZOY45L24TQMRQ7: the sim-resident pool answers wants near players; this item is for wants outside it.
